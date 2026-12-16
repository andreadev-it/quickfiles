//! Images made of pixels, as GPUI draws them.

use std::sync::Arc;
use gpui::{App, RenderImage};
use image::{Frame, RgbaImage};
use quickfiles_core::files::{Thumbnail, ThumbnailError};

/// The thumbnail as GPUI draws it, with its pixels in BGRA.
pub fn render_image(thumbnail: Thumbnail) -> Result<Arc<RenderImage>, ThumbnailError> {
    let Thumbnail { width, height, mut rgba } = thumbnail;
    for pixel in rgba.as_chunks_mut::<4>().0 {
        pixel.swap(0, 2);
    }
    let buffer = RgbaImage::from_raw(width, height, rgba)
        .ok_or_else(|| ThumbnailError::InvalidImage("fewer pixels than its size".to_string()))?;
    Ok(Arc::new(RenderImage::new([Frame::new(buffer)])))
}

/// Frees an image drawn no more: the windows keep every image they drew until
/// told to drop it.
pub fn drop_image(image: Arc<RenderImage>, cx: &mut App) {
    // Deferred, because the window that is updating now would be skipped
    cx.defer(move |cx| cx.drop_image(image, None));
}
