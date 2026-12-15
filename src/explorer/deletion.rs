use super::Explorer;
use crate::{
    files::{self, reason},
    modal::confirm,
    tabs::{RemovalPlan, RemovalTarget},
};
use gpui::{AppContext, Context, Window};
use std::{fmt::Write as _, fs, io, path::PathBuf};

impl Explorer {
    pub(super) fn delete_selection(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let paths = self.selection.deletion_paths(&self.rows);
        let detail = match paths.as_slice() {
            [] => return,
            [path] => format!("{} será movido para a Lixeira do Windows.", self.relative(path)),
            _ => {
                let mut detail = format!("{} itens serão movidos para a Lixeira do Windows:\n", paths.len());
                for path in &paths {
                    let relative = path.strip_prefix(&self.root).unwrap_or(path);
                    let _ = write!(detail, "\n{}", relative.display());
                }
                detail
            }
        };
        let task = cx.background_spawn(async move {
            let targets = paths.iter().map(|path| RemovalTarget::resolve(path)).collect::<io::Result<Vec<_>>>()?;
            Ok::<_, io::Error>((paths, targets))
        });
        cx.spawn_in(window, async move |this, cx| {
            let resolved = task.await;
            let _ = this.update_in(cx, |view, window, cx| match resolved {
                Ok((paths, targets)) => view.confirm_delete(paths, targets, detail, window, cx),
                Err(error) => {
                    view.error = Some(reason(error).into());
                    cx.notify();
                }
            });
        }).detach();
    }

    fn deletion_plans(&mut self, targets: &[RemovalTarget], cx: &mut Context<Self>) -> Option<Vec<RemovalPlan>> {
        let owner = self.owner.upgrade()?;
        let owner = owner.read(cx);
        match targets.iter().map(|target| owner.plan_removal(target, cx)).collect::<Result<_, _>>() {
            Ok(plans) => Some(plans),
            Err(message) => {
                self.error = Some(message.into());
                cx.notify();
                None
            }
        }
    }

    fn confirm_delete(
        &mut self, paths: Vec<PathBuf>, targets: Vec<RemovalTarget>, detail: String,
        window: &mut Window, cx: &mut Context<Self>,
    ) {
        if self.deletion_plans(&targets, cx).is_none() { return; }
        confirm("Mover para a Lixeira?", &detail, "Mover para a Lixeira", true, window, cx, move |view, window, cx| {
            let Some(mut plans) = view.deletion_plans(&targets, cx) else { return; };
            let owner = view.owner.clone();
            let root = view.root.clone();
            let task = cx.background_spawn(async move {
                let result = files::recycle_all(&root, &paths);
                // The shell can move only part of a batch. Keep tabs for targets still on disk.
                if result.is_err() {
                    plans.retain(|plan| fs::symlink_metadata(plan.path()).is_err_and(|error| error.kind() == io::ErrorKind::NotFound));
                }
                (plans, result)
            });
            cx.spawn_in(window, async move |this, cx| {
                let (plans, result) = task.await;
                // The Explorer can be released during disk I/O; reconcile tabs on its owner.
                let _ = owner.update_in(cx, |owner, window, cx| {
                    if !plans.is_empty() {
                        owner.documents_removed(&plans, window, cx);
                    }
                    if let Err(error) = &result {
                        owner.notice = format!("Não foi possível mover para a Lixeira: {error}");
                        cx.notify();
                    }
                });
                let _ = this.update(cx, |view, cx| {
                    view.error = result.err().map(|error| error.to_string().into());
                    view.refresh(cx);
                });
            }).detach();
        });
    }
}
