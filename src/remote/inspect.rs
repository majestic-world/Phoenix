use super::Hub;
use crate::files::relative;
use crate::{
    document,
    files::{self, Kind},
    repository::{self, Change, Side, Snapshot},
};
use anyhow::{Context, Result, ensure};
use notify::Watcher;
use serde_json::{Value, json};
use std::path::Path;
use std::sync::{
    Arc, Mutex,
    atomic::{AtomicU64, Ordering},
};
use std::{fs::File, io};

// Only retain a listing while an inspector is open. Files and patches are never cached.
pub(super) struct Subscription {
    _watcher: notify::RecommendedWatcher,
    epoch: Arc<AtomicU64>,
    listing: Mutex<Option<(u64, String, Value)>>,
}
impl Subscription {
    pub fn open(hub: &Hub, key: &str, path: &Path) -> Result<Arc<Self>> {
        let mut subscriptions = hub.inspectors.lock().unwrap();
        subscriptions.retain(|_, s| s.strong_count() > 0);
        if let Some(existing) = subscriptions.get(key).and_then(|s| s.upgrade()) {
            return Ok(existing);
        }
        let epoch = Arc::new(AtomicU64::new(0));
        let stamp = epoch.clone();
        let events = hub.events.clone();
        let mut watcher =
            notify::recommended_watcher(move |event: notify::Result<notify::Event>| {
                if let Ok(e) = event {
                    if matches!(e.kind, notify::EventKind::Access(_)) {
                        return;
                    }
                    if !e.paths.is_empty()
                        && e.paths
                            .iter()
                            .all(|p| p.file_name().is_some_and(|n| n == "index.lock"))
                    {
                        return;
                    }
                }
                stamp.fetch_add(1, Ordering::Release);
                let _ = events.send(u64::MAX);
            })?;
        let root = path
            .ancestors()
            .find(|p| p.join(".git").exists())
            .unwrap_or(path);
        watcher.watch(root, notify::RecursiveMode::Recursive)?;
        if root.join(".git").is_file() {
            for flag in ["--absolute-git-dir", "--git-common-dir"] {
                let meta = repository::text(root, &["rev-parse", "--path-format=absolute", flag])?;
                let meta = Path::new(&meta);
                if !meta.starts_with(root) {
                    watcher.watch(meta, notify::RecursiveMode::Recursive)?;
                }
            }
        }
        let result = Arc::new(Self {
            _watcher: watcher,
            epoch,
            listing: Default::default(),
        });
        subscriptions.insert(key.into(), Arc::downgrade(&result));
        Ok(result)
    }
    pub fn listing(&self, folder: &Path, op: &str, data: &Value) -> Result<Value> {
        let key = format!("{op}:{}:{}:{}", data["path"], data["history"], data["sha"]);
        let epoch = self.epoch.load(Ordering::Acquire);
        let mut cached = self.listing.lock().unwrap();
        if let Some((generation, last, listing)) = &*cached
            && *generation == epoch
            && *last == key
            && data["force"] != true
        {
            return Ok(listing.clone());
        }
        let listing = read(folder, op, data, false)?;
        *cached = Some((epoch, key, listing.clone()));
        Ok(listing)
    }
}

pub fn read(root: &Path, op: &str, data: &Value, dirty: bool) -> Result<Value> {
    if op == "git" {
        return git(root, data);
    }
    let mut path = root.to_owned();
    let relative = data["path"].as_str().context("Caminho inválido.")?;
    if !relative.is_empty() {
        for name in relative.split('/') {
            ensure!(
                !name.eq_ignore_ascii_case(".git") && files::invalid_name(name).is_none(),
                "Caminho fora do projeto."
            );
            path.push(name);
        }
    }
    if op == "file" {
        return document::web::preview(root, &path, dirty);
    }
    let guards = files::guard_folders(root, &path)?;
    let mut entries = Vec::new();
    files::for_each_child(guards.last().unwrap(), |name, kind| {
        if matches!(kind, Kind::File | Kind::Folder)
            && !name.eq_ignore_ascii_case(".git")
            && let Some(name) = name.to_str()
        {
            entries.push((kind != Kind::Folder, name.to_owned()));
        }
        Ok(())
    })?;
    entries.sort_unstable();
    Ok(json!(entries))
}
fn side(change: &Change) -> &'static str {
    match change.side {
        Side::Index => "Preparadas",
        Side::Worktree => "Alterações",
        Side::Branch(_) => "Commitado na branch",
        Side::Commit { .. } => "Commit",
    }
}
// Listing needs no read lock: busy files, deletions and submodules are changes too.
fn through_link(root: &Path, c: &Change) -> bool {
    if !matches!(c.side, Side::Worktree) {
        return false;
    }
    let mut path = root.to_owned();
    Path::new(&c.path).iter().any(|part| {
        path.push(part);
        path.symlink_metadata()
            .is_ok_and(|meta| files::kind(&meta) == Kind::Link)
    })
}

// Git for Windows may enumerate untracked files through a junction. Keep the
// actual worktree path pinned while Git reads it, not just during discovery.
fn pin_change(root: &Path, c: &Change) -> io::Result<Vec<File>> {
    if !matches!(c.side, Side::Worktree) {
        return Ok(Vec::new());
    }
    let path = root.join(&c.path);
    let parent = path.parent().ok_or(io::ErrorKind::InvalidInput)?;
    let mut guards = match files::guard_folders(root, parent) {
        Err(e) if c.code == 'D' && e.kind() == io::ErrorKind::NotFound => return Ok(Vec::new()),
        result => result?,
    };
    if c.code != 'D' {
        let file = relative::open(
            guards.last().unwrap(),
            path.file_name().ok_or(io::ErrorKind::InvalidInput)?,
            relative::Mode::Anchor,
        )?;
        if !matches!(files::kind(&file.metadata()?), Kind::File | Kind::Folder) {
            return Err(io::ErrorKind::InvalidInput.into());
        }
        guards.push(file);
    }
    Ok(guards)
}
fn git(folder: &Path, data: &Value) -> Result<Value> {
    let selected = data["sha"].as_str();
    let history = data["history"] == true || selected.is_some();
    ensure!(
        folder.ancestors().any(|p| p.join(".git").exists()),
        "Esta pasta não pertence a um repositório Git."
    );
    let snapshot = Snapshot::load(folder, None, history)
        .context("Falha ao consultar o Git. Confira a instalação e o repositório.")?;
    let commit = if let Some(sha) = selected {
        let c = snapshot
            .history
            .iter()
            .find(|c| c.sha == sha)
            .context("Commit não está mais no histórico.")?;
        Some(repository::commit_changes(&snapshot.root, c)?)
    } else {
        None
    };
    let changes = match &commit {
        Some(files) => files.iter().collect::<Vec<_>>(),
        None => snapshot.files.iter().chain(&snapshot.committed).collect(),
    };
    if let Some(path) = data["path"].as_str() {
        let c = changes
            .iter()
            .find(|c| c.path == path && data["side"] == side(c))
            .context("A comparação mudou. Atualize a lista.")?;
        let _guards = pin_change(&snapshot.root, c)
            .context("Caminho indisponível. Links e junções não são seguidos.")?;
        let patch =
            repository::patch(&snapshot.root, c, None)?.context("Comparação indisponível.")?;
        let text = String::from_utf8(patch.bytes)?;
        ensure!(
            !text.lines().any(|l| l.starts_with("Binary files ")),
            "Arquivo binário sem comparação textual."
        );
        return Ok(json!({"text":text}));
    }
    let files = changes
        .into_iter()
        .filter(|c| !through_link(&snapshot.root, c))
        .map(|c| {
            json!({
                "path":c.path,"previous":c.previous,"side":side(c),"code":c.code,
                "added":c.stat.map(|s|s.added),"deleted":c.stat.map(|s|s.deleted)
            })
        })
        .collect::<Vec<_>>();
    let commits = snapshot
        .history
        .iter()
        .map(|c| json!({"sha":c.sha,"subject":c.subject}))
        .collect::<Vec<_>>();
    Ok(json!({"branch":snapshot.branch,"files":files,"commits":commits}))
}
