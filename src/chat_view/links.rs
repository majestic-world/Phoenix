//! Links in an answer: web pages open in the browser, project files in a tab.
use super::{ChatView, OpenFile};
use gpui::Context;
use percent_encoding::percent_decode_str;
use std::path::{Component, Path, PathBuf};

/// Drop the position agents append to a path: `:12`, `:12:3`, `:12-20` or `#L12`.
fn without_position(target: &str) -> &str {
    let mut path = target.split_once('#').map_or(target, |(path, _)| path);
    while let Some((head, tail)) = path.rsplit_once(':')
        && !tail.is_empty()
        && tail.bytes().all(|b| b.is_ascii_digit() || b == b'-')
    {
        path = head;
    }
    path
}

/// The project file a link names. Anything outside the project has no target.
fn project_file(root: &Path, target: &str) -> Option<PathBuf> {
    let target = target.strip_prefix("file:///").unwrap_or(target);
    let decoded = percent_decode_str(target).decode_utf8().ok()?;
    let mut path = PathBuf::new();
    for part in root.join(without_position(&decoded)).components() {
        match part {
            Component::CurDir => {}
            Component::ParentDir => {
                path.pop();
            }
            part => path.push(part),
        }
    }
    (path != root && path.starts_with(root)).then_some(path)
}

impl ChatView {
    // The text comes from a model: never hand its other schemes or paths to the system.
    pub(super) fn open_link(&self, target: &str, cx: &mut Context<Self>) {
        let web = ["https://", "http://", "mailto:"]
            .iter()
            .any(|scheme| target.get(..scheme.len()).is_some_and(|s| s.eq_ignore_ascii_case(scheme)));
        if web {
            cx.open_url(target);
        } else if let Some(path) = project_file(&self.session.cwd, target).filter(|p| p.is_file()) {
            cx.emit(OpenFile(path));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::project_file;
    use std::path::Path;

    #[test]
    fn file_links_ignore_positions_and_never_leave_the_project() {
        let root = Path::new(r"C:\app");
        for target in [
            "src/main.rs", "./src/main.rs:12", "src/main.rs:12:3", "src/main.rs#L12-L20",
            "docs/../src/main.rs", r"C:\app\src\main.rs:7", "file:///C:/app/src/main.rs",
        ] {
            assert_eq!(project_file(root, target).as_deref(), Some(Path::new(r"C:\app\src\main.rs")), "{target}");
        }
        assert_eq!(project_file(root, "guia%20r%C3%A1pido.md").unwrap(), root.join("guia rápido.md"));
        for target in ["../fora.txt", r"C:\Windows\notepad.exe", "file:///C:/fora.exe", "#secao", "."] {
            assert!(project_file(root, target).is_none(), "{target}");
        }
    }
}
