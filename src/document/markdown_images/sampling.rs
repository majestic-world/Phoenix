use gpui::{prelude::*, *};
use image::{Frame, ImageBuffer, Rgba, imageops};
use std::{sync::Arc, time::Duration};

// The GPU's bilinear sampler skips fine strokes at small scales. Paint immediately,
// then replace it with a filtered bitmap once the pane has stopped resizing.
pub(super) fn picture(image: Arc<RenderImage>) -> impl IntoElement {
    canvas(
        |_, _, _| (),
        move |bounds, _, window, cx| {
            let scale = window.scale_factor();
            let width = (f32::from(bounds.size.width) * scale).round() as u32;
            let height = (f32::from(bounds.size.height) * scale).round() as u32;
            let size = image.size(0);
            let bitmap = if width > 0
                && height > 0
                && width < size.width.0 as u32
                && height <= size.height.0 as u32
            {
                let key = (u64::from(width) << 32) | u64::from(height);
                let state = window.with_id(image.id.0, |window| {
                    window.use_keyed_state(key, cx, |_, cx| {
                        Sample::new(image.clone(), width, height, cx)
                    })
                });
                state.read(cx).bitmap.clone().unwrap_or(image)
            } else {
                image
            };
            let _ = window.paint_image(bounds, bounds, Default::default(), bitmap, 0, false);
        },
    )
    .absolute()
    .inset_0()
    .size_full()
}

struct Sample {
    bitmap: Option<Arc<RenderImage>>,
    _task: Task<()>,
}

impl Sample {
    fn new(image: Arc<RenderImage>, width: u32, height: u32, cx: &mut Context<Self>) -> Self {
        cx.on_release(|sample, cx| {
            if let Some(bitmap) = sample.bitmap.take() {
                cx.drop_image(bitmap, None);
            }
        })
        .detach();
        let task = cx.spawn(async move |this, cx| {
            cx.background_executor()
                .timer(Duration::from_millis(100))
                .await;
            let bitmap = cx
                .background_executor()
                .spawn(async move { downsample(&image, width, height) })
                .await;
            let _ = this.update(cx, |sample, cx| {
                sample.bitmap = Some(bitmap);
                cx.notify();
            });
        });
        Self {
            bitmap: None,
            _task: task,
        }
    }
}

fn downsample(image: &RenderImage, width: u32, height: u32) -> Arc<RenderImage> {
    let size = image.size(0);
    // Resize each channel independently, keeping GPUI's BGRA byte order.
    let pixels = ImageBuffer::<Rgba<u8>, _>::from_raw(
        size.width.into(),
        size.height.into(),
        image.as_bytes(0).unwrap(),
    )
    .unwrap();
    let filtered = imageops::resize(&pixels, width, height, imageops::FilterType::Lanczos3);
    Arc::new(RenderImage::new([Frame::new(filtered)]))
}

#[cfg(test)]
mod tests {
    use super::{Frame, ImageBuffer, RenderImage, Rgba, downsample};

    #[test]
    fn fine_stripes_are_filtered_instead_of_disappearing_between_samples() {
        let stripes = ImageBuffer::from_fn(64, 16, |x, _| {
            Rgba([0, 0, if x % 4 == 0 { 255 } else { 0 }, 255])
        });
        let source = RenderImage::new([Frame::new(stripes)]);
        let small = downsample(&source, 16, 4);
        let center = &small.as_bytes(0).unwrap()[32..36];
        assert!(matches!(center, [0, 0, 60..=68, 255]), "{center:?}");
    }
}
