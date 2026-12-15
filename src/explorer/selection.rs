use super::{Entry, Row};
use std::{collections::HashSet, path::{Path, PathBuf}};

#[derive(Default)]
pub(super) struct Selection {
    paths: HashSet<PathBuf>,
    anchor: Option<PathBuf>,
}

fn entry(row: &Row) -> Option<&Entry> {
    match row {
        Row::Entry(_, entry) => Some(entry),
        Row::Note(..) | Row::Create(..) => None,
    }
}

impl Selection {
    pub(super) fn contains(&self, path: &Path) -> bool {
        self.paths.contains(path)
    }

    pub(super) fn is_multiple(&self) -> bool {
        self.paths.len() > 1
    }

    pub(super) fn entries<'a>(&'a self, rows: &'a [Row]) -> impl Iterator<Item = &'a Entry> {
        rows.iter().filter_map(entry).filter(|entry| self.contains(&entry.path))
    }

    pub(super) fn deletion_paths(&self, rows: &[Row]) -> Vec<PathBuf> {
        // A selected ancestor is an expanded folder. Recycling it includes its selected descendants.
        self.entries(rows)
            .filter(|entry| !entry.path.ancestors().skip(1).any(|path| self.contains(path)))
            .map(|entry| entry.path.clone())
            .collect()
    }

    pub(super) fn mark(&mut self, path: Option<&Path>) -> bool {
        if self.anchor.as_deref() == path && self.paths.len() == usize::from(path.is_some())
            && path.is_none_or(|path| self.contains(path))
        {
            return false;
        }
        self.paths.clear();
        self.paths.extend(path.map(Path::to_owned));
        self.anchor = path.map(Path::to_owned);
        true
    }

    pub(super) fn toggle(&mut self, path: &Path) {
        if !self.paths.remove(path) {
            self.paths.insert(path.to_owned());
        }
        self.anchor = Some(path.to_owned());
    }

    pub(super) fn range(&mut self, target: &Path, rows: &[Row], additive: bool) {
        let index = |path: &Path| rows.iter().position(|row| entry(row).is_some_and(|entry| entry.path == path));
        let Some(end) = index(target) else { return; };
        let anchor = self.anchor.as_deref().and_then(index);
        if !additive { self.paths.clear(); }
        let start = anchor.unwrap_or(end);
        for entry in rows[start.min(end)..=start.max(end)].iter().filter_map(entry) {
            if !additive || !self.contains(&entry.path) {
                self.paths.insert(entry.path.clone());
            }
        }
        if anchor.is_none() { self.anchor = Some(target.to_owned()); }
    }

    pub(super) fn retain_visible(&mut self, rows: &[Row]) {
        if self.paths.is_empty() && self.anchor.is_none() { return; }
        let mut anchor_visible = false;
        let visible = rows.iter().filter_map(entry).map(|entry| entry.path.as_path()).filter(|path| {
            anchor_visible |= self.anchor.as_deref() == Some(*path);
            self.contains(path)
        }).collect::<HashSet<_>>();
        self.paths.retain(|path| visible.contains(path.as_path()));
        if !anchor_visible { self.anchor = None; }
    }
}

#[cfg(test)]
mod tests {
    use super::super::Kind;
    use super::*;
    use std::sync::Arc;

    fn row(depth: usize, path: &str, kind: Kind) -> Row {
        Row::Entry(depth, Arc::new(Entry {
            path: path.into(), name: path.to_owned().into(), search: path.to_owned(), kind,
        }))
    }

    #[test]
    fn toggling_and_reversing_a_range_keeps_its_anchor_and_skips_notes() {
        let rows = [row(0, "a", Kind::File), Row::Note(0, "note"), row(0, "b", Kind::File), row(0, "c", Kind::File)];
        let mut selection = Selection::default();
        selection.toggle(Path::new("a"));
        selection.toggle(Path::new("c"));
        selection.range(Path::new("b"), &rows, true);
        assert_eq!(selection.deletion_paths(&rows), [Path::new("a"), Path::new("b"), Path::new("c")]);
        selection.range(Path::new("a"), &rows, false);
        selection.range(Path::new("b"), &rows, false);
        assert_eq!(selection.deletion_paths(&rows), [Path::new("b"), Path::new("c")]);
        selection.toggle(Path::new("b"));
        assert_eq!(selection.deletion_paths(&rows), [Path::new("c")]);
    }

    #[test]
    fn deletion_omits_selected_descendants_and_never_keeps_hidden_entries() {
        let rows = [row(0, "folder", Kind::Folder), row(1, "folder/child", Kind::File), row(0, "outside", Kind::File)];
        let mut selection = Selection::default();
        selection.mark(Some(Path::new("folder")));
        selection.range(Path::new("outside"), &rows, false);
        assert_eq!(selection.deletion_paths(&rows), [Path::new("folder"), Path::new("outside")]);
        selection.retain_visible(&rows[2..]);
        assert!(!selection.is_multiple());
        assert_eq!(selection.deletion_paths(&rows), [Path::new("outside")]);
        selection.range(Path::new("folder/child"), &rows, false);
        assert_eq!(selection.deletion_paths(&rows), [Path::new("folder/child")]);
    }
}
