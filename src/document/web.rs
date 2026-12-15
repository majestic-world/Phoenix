use super::{EDIT_BYTES, PREVIEW_BYTES, is_binary, open_file, raster};
use anyhow::{Result, bail, ensure};
use base64::{Engine, engine::general_purpose::STANDARD};
use image::{ExtendedColorType, ImageEncoder, codecs::png::PngEncoder};
use serde_json::{Value, json};
use std::{io::Read, path::Path};

pub(crate) fn preview(root: &Path, path: &Path, dirty: bool) -> Result<Value> {
    let mut file = open_file(root, path)?.map_err(anyhow::Error::msg)?;
    let size = file.metadata()?.len();
    if let Some(preview) = raster::load(&mut file, size, path)? {
        let image = preview.map_err(anyhow::Error::msg)?;
        let size = image.size(0);
        let mut pixels = image.as_bytes(0).unwrap().to_vec();
        for pixel in pixels.chunks_exact_mut(4) {
            pixel.swap(0, 2);
        }
        let mut png = Vec::new();
        PngEncoder::new(&mut png).write_image(
            &pixels,
            size.width.0 as u32,
            size.height.0 as u32,
            ExtendedColorType::Rgba8,
        )?;
        return Ok(json!({"image":STANDARD.encode(png)}));
    }
    let limit = if size > EDIT_BYTES as u64 {
        PREVIEW_BYTES
    } else {
        EDIT_BYTES
    };
    let mut bytes = Vec::new();
    file.take(limit as u64 + 1).read_to_end(&mut bytes)?;
    let truncated = bytes.len() > limit;
    if truncated {
        bytes.truncate(PREVIEW_BYTES)
    }
    let text = match std::str::from_utf8(&bytes) {
        Ok(s) => s,
        Err(e) if truncated && e.error_len().is_none() => {
            std::str::from_utf8(&bytes[..e.valid_up_to()])?
        }
        Err(_) => bail!("Arquivo binário ou sem codificação UTF-8."),
    };
    ensure!(!is_binary(text), "Conteúdo binário.");
    Ok(json!({"text":text,"truncated":truncated,"dirty":dirty}))
}
