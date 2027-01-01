//! Pictures the user picks as project icons. The profile keeps a small copy of each, so
//! moving or deleting the original changes nothing.
use super::{Preferences, Profile};
use crate::{Phoenix, document};
use anyhow::{Context as _, Result, anyhow};
use gpui::*;
use image::{ImageFormat, Rgba, RgbaImage, imageops};
use rfd::AsyncFileDialog;
use std::{
    fs,
    path::{Path, PathBuf},
};

/// Longest side of a stored icon: twice the rail's tile, for scaled displays.
const SIDE: u32 = 36;
const EXTENSIONS: [&str; 15] = [
    "ico", "png", "jpg", "jpeg", "svg", "webp", "gif", "bmp", "tif", "tiff", "tga", "qoi", "avif", "heic", "heif",
];

fn folder() -> Result<PathBuf> {
    Ok(Preferences::path()?.with_file_name("project-icons"))
}

/// Store a small PNG copy of `source` in `folder` and return its file name. Each pick gets
/// a file of its own: GPUI caches pictures by path, and deleting one never affects another.
fn import(source: &Path, folder: &Path) -> Result<String> {
    let picture = document::load_picture(source)?.map_err(|problem| anyhow!(problem))?;
    let size = picture.size(0);
    let pixels = picture.as_bytes(0).context("Imagem vazia")?.to_vec();
    let mut pixels = RgbaImage::from_raw(size.width.0 as u32, size.height.0 as u32, pixels).context("Imagem vazia")?;
    // Weigh colors by opacity, or hidden colors of transparent pixels bleed into the edges.
    for Rgba([b, g, r, a]) in pixels.pixels_mut() {
        let weigh = |c: u8| (u16::from(c) * u16::from(*a) / 255) as u8;
        (*b, *g, *r) = (weigh(*r), weigh(*g), weigh(*b));
    }
    let (w, h) = pixels.dimensions();
    let longest = w.max(h);
    if longest > SIDE {
        let fit = |side: u32| (side * SIDE / longest).max(1);
        pixels = imageops::resize(&pixels, fit(w), fit(h), imageops::FilterType::Lanczos3);
    }
    for Rgba([r, g, b, a]) in pixels.pixels_mut().filter(|p| p.0[3] > 0) {
        let restore = |c: u8| (u16::from(c) * 255 / u16::from(*a)).min(255) as u8;
        (*r, *g, *b) = (restore(*r), restore(*g), restore(*b));
    }
    fs::create_dir_all(folder)?;
    let mut file = tempfile::Builder::new().prefix("icon-").suffix(".png").tempfile_in(folder)?;
    pixels.write_to(file.as_file_mut(), ImageFormat::Png)?;
    let (_, path) = file.keep()?;
    Ok(super::folder_name(&path))
}

impl Preferences {
    /// The picture the user gave a project, if any.
    pub(super) fn project_icon(&self, root: &Path) -> Option<PathBuf> {
        let name = self.project_icons.get(root)?;
        Some(folder().ok()?.join(name))
    }
}

impl Profile {
    /// Delete stored icons once the saved profile no longer names them.
    pub(super) fn discard_icons(&self, names: impl IntoIterator<Item = String>) {
        let Ok(folder) = folder() else { return };
        for name in names {
            if !self.saved.project_icons.values().any(|used| *used == name) {
                // A leftover copy is harmless.
                let _ = fs::remove_file(folder.join(name));
            }
        }
    }
}

impl Phoenix {
    pub(super) fn pick_project_icon(&mut self, root: PathBuf, w: &mut Window, cx: &mut Context<Self>) {
        let picker = AsyncFileDialog::new()
            .set_parent(w)
            .set_title("Escolher ícone do projeto")
            .add_filter("Imagens", &EXTENSIONS);
        cx.spawn_in(w, async move |this, cx| {
            let Some(file) = picker.pick_file().await else { return };
            let source = file.path().to_path_buf();
            let stored = cx.background_executor().spawn(async move { import(&source, &folder()?) }).await;
            let _ = this.update(cx, |v, cx| {
                match stored {
                    // The project may have left the rail while the dialog was open.
                    Ok(name) if !v.prefs.folders.contains(&root) => v.prefs.discard_icons([name]),
                    Ok(name) => {
                        let old = v.prefs.project_icons.insert(root, name);
                        v.persist();
                        v.prefs.discard_icons(old);
                    }
                    Err(e) => v.notice = format!("Não foi possível usar a imagem como ícone: {e:#}"),
                }
                cx.notify();
            });
        })
        .detach();
    }

    pub(super) fn restore_project_icon(&mut self, root: &Path, cx: &mut Context<Self>) {
        if let Some(old) = self.prefs.project_icons.remove(root) {
            self.persist();
            self.prefs.discard_icons([old]);
            cx.notify();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{SIDE, import};
    use image::{DynamicImage, ImageFormat, Rgba, RgbaImage};
    use std::fs;

    #[test]
    fn picked_pictures_become_small_pngs_that_keep_colors_and_proportions() {
        let dir = tempfile::tempdir().unwrap();
        let icons = dir.path().join("icons");
        let image = DynamicImage::ImageRgba8(RgbaImage::from_pixel(200, 100, Rgba([220, 40, 10, 255])));
        let mut sources = Vec::new();
        for (name, format) in [
            ("a.ico", ImageFormat::Ico),
            ("a.png", ImageFormat::Png),
            ("a.jpg", ImageFormat::Jpeg),
            ("a.webp", ImageFormat::WebP),
            ("a.bmp", ImageFormat::Bmp),
        ] {
            let source = dir.path().join(name);
            if format == ImageFormat::Jpeg {
                DynamicImage::ImageRgb8(image.to_rgb8()).save_with_format(&source, format).unwrap();
            } else {
                image.save_with_format(&source, format).unwrap();
            }
            sources.push(source);
        }
        let svg = dir.path().join("a.svg");
        fs::write(
            &svg,
            r##"<svg xmlns="http://www.w3.org/2000/svg" width="20" height="10"><rect width="20" height="10" fill="#dc280a"/></svg>"##,
        )
        .unwrap();
        sources.push(svg);
        for source in sources {
            let name = import(&source, &icons).unwrap();
            let icon = image::open(icons.join(name)).unwrap().to_rgba8();
            assert_eq!(icon.dimensions(), (SIDE, SIDE / 2), "{source:?}");
            let Rgba([r, g, b, a]) = *icon.get_pixel(SIDE / 2, SIDE / 4);
            assert!(r > 210 && g.abs_diff(40) < 10 && b < 20 && a == 255, "{source:?}: {r} {g} {b} {a}");
        }
    }

    #[test]
    fn hidden_colors_of_transparent_pixels_stay_out_of_the_edges() {
        let dir = tempfile::tempdir().unwrap();
        let source = dir.path().join("a.png");
        RgbaImage::from_fn(256, 256, |x, _| if x < 130 { Rgba([255, 255, 255, 255]) } else { Rgba([0, 0, 0, 0]) })
            .save(&source)
            .unwrap();
        let name = import(&source, dir.path()).unwrap();
        let icon = image::open(dir.path().join(name)).unwrap().to_rgba8();
        assert!(icon.pixels().any(|p| p.0[3] > 0 && p.0[3] < 255));
        for pixel in icon.pixels().filter(|p| p.0[3] > 16) {
            assert!(pixel.0[0] > 235, "{pixel:?}");
        }
    }

    #[test]
    fn a_file_that_is_not_a_picture_is_refused_and_stores_nothing() {
        let dir = tempfile::tempdir().unwrap();
        let icons = dir.path().join("icons");
        for name in ["a.png", "a.ico", "a.svg", "a.txt"] {
            let source = dir.path().join(name);
            fs::write(&source, "texto comum").unwrap();
            assert!(import(&source, &icons).is_err(), "{name}");
        }
        assert!(import(&dir.path().join("ausente.png"), &icons).is_err());
        assert!(!icons.exists());
    }
}
