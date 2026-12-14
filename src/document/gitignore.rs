//! Complete a literal path relative to the directory containing this .gitignore.
use crate::files::{self, Kind};
use gpui::{App, AppContext as _, Context, Task, Window};
use gpui_kit::component::input::{CompletionProvider, EditorState, Rope, RopeExt};
use lsp_types::{
    CompletionContext, CompletionItem, CompletionItemKind, CompletionResponse, CompletionTextEdit,
    Range, TextEdit,
};
use std::{
    borrow::Cow,
    ffi::OsStr,
    io,
    path::{Path, PathBuf},
    rc::Rc,
    sync::Arc,
    time::Duration,
};

const MAX_ENTRIES: usize = 8192;
const MAX_RESULTS: usize = 64;

pub(super) fn configure(editor: &mut EditorState, root: &Path, path: &Path, cx: &mut Context<EditorState>) {
    if editor.lsp_mut().completion_provider.take().is_some() {
        // Also cancel requests in flight: a move need not change the editor's revision.
        editor.dismiss_lsp_overlays(cx);
    }
    if path.file_name().is_some_and(|name| name.eq_ignore_ascii_case(".gitignore"))
        && let Some(base) = path.parent()
        && let Ok(relative) = base.strip_prefix(root)
        && !relative.iter().any(|part| part.to_str().is_some_and(internal))
    {
        editor.lsp_mut().completion_provider = Some(Rc::new(Paths {
            root: Arc::from(root),
            base: base.to_owned(),
        }));
    }
}

struct Paths {
    root: Arc<Path>,
    base: PathBuf,
}

impl CompletionProvider for Paths {
    fn is_completion_trigger(&self, _: usize, text: &str, _: &mut App) -> bool {
        !text.is_empty() && !text.contains(char::is_control)
    }

    fn completions(
        &self,
        text: &Rope,
        offset: usize,
        _: CompletionContext,
        _: &mut Window,
        cx: &mut App,
    ) -> Task<anyhow::Result<CompletionResponse>> {
        let Some(query) = Query::at(&self.base, text, offset) else {
            return Task::ready(Ok(CompletionResponse::Array(Vec::new())));
        };
        let root = self.root.clone();
        // The editor drops the previous task on every edit or caret move.
        let delay = cx.background_executor().timer(Duration::from_millis(55));
        cx.background_spawn(async move {
            delay.await;
            Ok(CompletionResponse::Array(query.items(&root)))
        })
    }
}

fn internal(name: &str) -> bool {
    const PRIVATE: &str = ".phoenix-";
    name.eq_ignore_ascii_case(".git")
        || name.get(..PRIVATE.len()).is_some_and(|start| start.eq_ignore_ascii_case(PRIVATE))
}

/// Decode Git escapes, never treating a backslash as a Windows separator.
fn literal(part: &str) -> Option<Cow<'_, str>> {
    if part.contains(['*', '?', ':']) { return None; }
    if !part.contains('\\') { return Some(Cow::Borrowed(part)); }
    let mut result = String::with_capacity(part.len());
    let mut chars = part.chars();
    while let Some(c) = chars.next() {
        result.push(if c == '\\' {
            match chars.next()? {
                escaped @ ('!' | '#' | ' ' | '[' | ']') => escaped,
                _ => return None,
            }
        } else { c });
    }
    Some(Cow::Owned(result))
}

fn escaped(label: &str) -> String {
    let mut pattern = String::with_capacity(label.len());
    for (index, c) in label.char_indices() {
        if matches!(c, '[' | ']' | '*' | '?' | '\\') || (index == 0 && matches!(c, '#' | '!')) {
            pattern.push('\\');
        }
        pattern.push(c);
    }
    pattern
}

struct Query {
    folder: PathBuf,
    prefix: String,
    range: Range,
    before_slash: bool,
}

impl Query {
    fn at(base: &Path, text: &Rope, offset: usize) -> Option<Self> {
        let column = text.offset_to_point(offset).column;
        if column > 4096 || text.char_at(offset - column) == Some('#') { return None; }
        let line = text.slice(offset - column..offset).to_string();
        let pattern = line.strip_prefix('!').unwrap_or(&line);
        let pattern = pattern.strip_prefix('/').unwrap_or(pattern);
        let mut folder = base.to_owned();
        let mut parts = pattern.split('/');
        let leaf = parts.next_back()?;
        for (depth, part) in parts.enumerate() {
            let name = literal(part)?;
            if depth >= 64 || files::invalid_name(&name).is_some() || internal(&name) {
                return None;
            }
            folder.push(name.as_ref());
        }
        let before_slash = text.char_at(offset) == Some('/');
        // GPUI's fallback range is a word. Replace just this component, including
        // an existing separator so accepting a folder never leaves a double slash.
        let range = Range::new(
            text.offset_to_position(offset - leaf.len()),
            text.offset_to_position(offset + usize::from(before_slash)),
        );
        Some(Self { folder, prefix: literal(leaf)?.into_owned(), range, before_slash })
    }

    fn items(&self, root: &Path) -> Vec<CompletionItem> {
        let Ok(_guards) = files::guard_folders(root, &self.folder) else { return Vec::new() };
        let mut matches = Vec::new();
        let mut visited = 0;
        let mut add = |name: &OsStr, kind: Kind| -> io::Result<()> {
            visited += 1;
            if let Some(name) = name.to_str()
                && !internal(name)
                && (kind == Kind::Folder || (kind == Kind::File && !self.before_slash && name != self.prefix))
            {
                let mut chars = name.chars().flat_map(char::to_lowercase);
                if self.prefix.chars().flat_map(char::to_lowercase).all(|c| chars.next() == Some(c)) {
                    matches.push((kind == Kind::File, name.to_lowercase(), name.to_owned()));
                }
            }
            if matches.len() == MAX_RESULTS || visited == MAX_ENTRIES {
                return Err(io::ErrorKind::Interrupted.into());
            }
            Ok(())
        };
        // Only enumerate the pinned folder. Partial results suffice on interruption.
        #[cfg(windows)]
        let _ = files::for_each_child(_guards.last().expect("pinned root"), &mut add);
        #[cfg(not(windows))]
        if let Ok(entries) = std::fs::read_dir(&self.folder) {
            for entry in entries.take(MAX_ENTRIES).flatten() {
                let Ok(metadata) = entry.metadata() else { continue };
                if add(&entry.file_name(), files::kind(&metadata)).is_err() { break; }
            }
        }
        matches.sort_unstable();
        matches.into_iter().map(|(file, _, mut label)| {
            if !file { label.push('/'); }
            CompletionItem {
                kind: Some(if file { CompletionItemKind::FILE } else { CompletionItemKind::FOLDER }),
                filter_text: Some(self.prefix.clone()),
                text_edit: Some(CompletionTextEdit::Edit(TextEdit {
                    range: self.range,
                    new_text: escaped(&label),
                })),
                label,
                ..Default::default()
            }
        }).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use tempfile::tempdir;

    fn accept(root: &Path, base: &Path, source: &str, label: &str) -> String {
        let (left, right) = source.split_once('|').unwrap();
        let mut text = Rope::from_str(&format!("{left}{right}"));
        let query = Query::at(base, &text, left.len()).unwrap();
        let item = query.items(root).into_iter().find(|item| item.label == label).unwrap();
        let Some(CompletionTextEdit::Edit(edit)) = item.text_edit else { panic!("missing edit") };
        let range = text.position_to_offset(&edit.range.start)..text.position_to_offset(&edit.range.end);
        text.replace(range, &edit.new_text);
        text.to_string()
    }

    #[test]
    fn completes_from_the_containing_folder_without_replacing_the_rest_of_the_rule() {
        let project = tempdir().unwrap();
        let root = project.path();
        let base = root.join("package");
        fs::create_dir_all(base.join("saída [2]")).unwrap();
        fs::write(base.join("saída [2]/meu arquivo.txt"), "").unwrap();
        assert_eq!(accept(root, &base, "# regra\n!/SAÍ|/file\nnext", "saída [2]/"),
            "# regra\n!/saída \\[2\\]/file\nnext");
        assert_eq!(accept(root, &base, r"!/saída \[2\]/meu\ ar|   ", "meu arquivo.txt"),
            r"!/saída \[2\]/meu arquivo.txt   ");
    }

    #[test]
    fn escapes_leading_markers_and_offers_dotfiles_but_not_private_entries() {
        let project = tempdir().unwrap();
        let root = project.path();
        for name in ["#config", "!notes", ".env", ".phoenix-save-copy"] {
            fs::write(root.join(name), "").unwrap();
        }
        for name in [".git", ".phoenix-staging"] { fs::create_dir(root.join(name)).unwrap(); }
        assert_eq!(accept(root, root, r"\#c|", "#config"), r"\#config");
        assert_eq!(accept(root, root, r"\!n|", "!notes"), r"\!notes");
        let items = Query::at(root, &Rope::from_str("."), 1).unwrap().items(root);
        assert_eq!(items.into_iter().map(|item| item.label).collect::<Vec<_>>(), [".env"]);
    }

    #[test]
    fn rejects_comments_globs_and_paths_outside_the_visible_tree() {
        for line in ["# src", "!../", "//server/", "a//", "C:/", r"..\folder/", "**/", ".Git/", "!.phoenix-staging/"] {
            assert!(Query::at(Path::new("project"), &Rope::from_str(line), line.len()).is_none(), "{line}");
        }
    }

    #[cfg(windows)]
    #[test]
    fn junctions_are_neither_suggested_nor_followed() {
        let project = tempdir().unwrap();
        let root = project.path();
        let outside = tempdir().unwrap();
        fs::write(outside.path().join("secret"), "").unwrap();
        let junction = std::process::Command::new("cmd.exe").args(["/d", "/c", "mklink", "/j"])
            .arg(root.join("link")).arg(outside.path()).output().unwrap();
        assert!(junction.status.success(), "{}", String::from_utf8_lossy(&junction.stderr));
        for line in ["li", "link/"] {
            assert!(Query::at(root, &Rope::from_str(line), line.len()).unwrap().items(root).is_empty());
        }
    }
}
