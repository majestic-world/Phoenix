use super::BINARY;
use crate::{
    document::{
        raster::{self, Preview},
        scrollable_picture,
    },
    repository::{self, Change, Side},
    theme::palette,
};
use gpui::{prelude::*, *};
use std::path::Path;

pub(super) struct ImageVersions {
    before: Option<Preview>,
    after: Option<Preview>,
}

pub(super) struct Images {
    versions: ImageVersions,
    before_scroll: ScrollHandle,
    after_scroll: ScrollHandle,
}

impl ImageVersions {
    pub(super) fn load(root: &Path, change: &Change) -> Option<Self> {
        // An empty revision names the index (:path); only the worktree comes from disk.
        let (old, new) = match &change.side {
            Side::Index => ("HEAD", Some("")),
            Side::Worktree => ("", None),
            Side::Branch(fork) => (fork.as_str(), Some("HEAD")),
            Side::Commit { parent, sha } => (parent.as_str(), Some(sha.as_str())),
        };
        let before = !matches!(change.code, 'A' | '?');
        let after = change.code != 'D';
        let original = change.previous.as_deref().unwrap_or(&change.path);
        let left = if before {
            load_version(root, Some(old), original)
        } else {
            None
        };
        let right = if after {
            load_version(root, new, &change.path)
        } else {
            None
        };
        if left.is_none() && right.is_none() {
            return None;
        }
        Some(Self {
            before: before.then_some(left.unwrap_or(Err(BINARY))),
            after: after.then_some(right.unwrap_or(Err(BINARY))),
        })
    }

    pub(super) fn install(self, cx: &mut Context<Images>) -> Images {
        cx.on_release(|images, cx| {
            let versions = &mut images.versions;
            for preview in [versions.before.take(), versions.after.take()]
                .into_iter()
                .flatten()
            {
                if let Ok(image) = preview {
                    cx.drop_image(image, None);
                }
            }
        })
        .detach();
        Images {
            versions: self,
            before_scroll: ScrollHandle::new(),
            after_scroll: ScrollHandle::new(),
        }
    }
}

fn load_version(root: &Path, revision: Option<&str>, path: &str) -> Option<Preview> {
    let Some(revision) = revision else {
        return raster::load_file(root, &root.join(path))
            .unwrap_or_else(|e| Some(Err(crate::files::reason(e))));
    };
    let name = Path::new(path);
    let bytes = repository::preview_blob(root, revision, path, raster::MAX_FILE_BYTES, |prefix| {
        raster::recognizes(prefix, name)
    });
    match bytes {
        Ok(bytes) => {
            raster::load_blob(&bytes?, name).unwrap_or_else(|e| Some(Err(crate::files::reason(e))))
        }
        Err(_) => Some(Err("Não foi possível ler esta versão do arquivo no Git.")),
    }
}

impl Render for Images {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let column = |title: &'static str, preview: &Preview, scroll: &ScrollHandle| {
            div()
                .id(title)
                .flex()
                .flex_col()
                .flex_1()
                .min_w_0()
                .min_h_0()
                .h_full()
                .overflow_hidden()
                .child(match preview {
                    Ok(image) => scrollable_picture(image, title.into(), scroll),
                    Err(message) => div()
                        .id("image-status")
                        .role(Role::Status)
                        .aria_label(*message)
                        .p_3()
                        .text_sm()
                        .text_color(rgb(palette().muted))
                        .child(*message)
                        .into_any_element(),
                })
        };
        div()
            .flex()
            .flex_1()
            .min_h_0()
            .min_w_0()
            .overflow_hidden()
            .when_some(self.versions.before.as_ref(), |row, preview| {
                row.child(
                    column("Antes", preview, &self.before_scroll)
                        .when(self.versions.after.is_some(), |col| {
                            col.border_r_1().border_color(rgb(palette().line))
                        }),
                )
            })
            .when_some(self.versions.after.as_ref(), |row, preview| {
                row.child(column("Depois", preview, &self.after_scroll))
            })
    }
}

#[cfg(test)]
mod tests {
    use super::ImageVersions;
    use crate::repository::{self, Side, Snapshot, patch, run};
    use image::{Rgb, RgbImage};
    use std::fs;

    #[test]
    fn binary_diff_uses_each_snapshot_even_when_disk_has_newer_pixels() -> anyhow::Result<()> {
        let repo = tempfile::tempdir()?;
        let root = repo.path();
        repository::init(root)?;
        let path = root.join("ação [1].png");
        let write = |width| RgbImage::from_pixel(width, 1, Rgb([12, 34, 56])).save(&path);
        let widths = |side, expected| -> anyhow::Result<()> {
            let snapshot = Snapshot::load(root, None, false)?;
            let change = snapshot.files.iter().find(|c| c.side == side).unwrap();
            let patch = patch(root, change, None)?.unwrap();
            assert!(patch.files.iter().any(|file| file.is_binary()));
            let images = ImageVersions::load(root, change).unwrap();
            let actual = [images.before, images.after]
                .map(|v| v.map(|image| image.unwrap().size(0).width.0));
            assert_eq!(actual, expected);
            Ok(())
        };
        write(1)?;
        widths(Side::Worktree, [None, Some(1)])?;
        run(root, &["add", "-A"])?;
        write(2)?;
        widths(Side::Index, [None, Some(1)])?;
        widths(Side::Worktree, [Some(1), Some(2)])?;
        fs::remove_file(path)?;
        widths(Side::Worktree, [Some(1), None])?;
        fs::write(root.join("data.bin"), [0, 1, 2])?;
        let snapshot = Snapshot::load(root, None, false)?;
        let binary = snapshot
            .files
            .iter()
            .find(|c| c.path == "data.bin")
            .unwrap();
        assert!(ImageVersions::load(root, binary).is_none());
        Ok(())
    }
}
