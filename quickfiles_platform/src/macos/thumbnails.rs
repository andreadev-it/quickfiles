//! Thumbnails from Quick Look, which keeps them in the cache of macOS.

use std::fs;
use std::path::Path;
use std::sync::mpsc;
use block2::RcBlock;
use image::ImageFormat;
use objc2::AllocAnyThread;
use objc2::rc::autoreleasepool;
use objc2_app_kit::{NSBitmapImageFileType, NSBitmapImageRep};
use objc2_core_foundation::CGSize;
use objc2_foundation::{NSDictionary, NSError, NSString, NSURL};
use objc2_quick_look_thumbnailing::{QLThumbnailGenerationRequest, QLThumbnailGenerationRequestRepresentationTypes, QLThumbnailGenerator, QLThumbnailRepresentation};
use quickfiles_core::files::{FileOpError, THUMBNAIL_SIZE, Thumbnail, ThumbnailError};

/// Quick Look's thumbnail, or the one `make` creates for the images it can't read.
pub fn thumbnail(path: &Path, make: impl FnOnce() -> Result<Thumbnail, ThumbnailError>) -> Result<Thumbnail, ThumbnailError> {
    match quick_look_thumbnail(path) {
        Err(ThumbnailError::UnsupportedFormat) => make(),
        result => result,
    }
}

fn quick_look_thumbnail(path: &Path) -> Result<Thumbnail, ThumbnailError> {
    let path = std::path::absolute(path).map_err(FileOpError::from)?;
    // Quick Look would only say that it has no thumbnail
    fs::metadata(&path).map_err(FileOpError::from)?;
    let png = autoreleasepool(|_| request_png(&path)).ok_or(ThumbnailError::UnsupportedFormat)?;
    let image = image::load_from_memory_with_format(&png, ImageFormat::Png)
        .map_err(|e| ThumbnailError::InvalidImage(e.to_string()))?
        .into_rgba8();
    Ok(Thumbnail { width: image.width(), height: image.height(), rgba: image.into_raw() })
}

/// Quick Look answers on another thread: this one waits for it.
fn request_png(path: &Path) -> Option<Vec<u8>> {
    let url = NSURL::fileURLWithPath(&NSString::from_str(&path.to_string_lossy()));
    let size = CGSize::new(f64::from(THUMBNAIL_SIZE), f64::from(THUMBNAIL_SIZE));
    // SAFETY: the arguments are valid objects and plain values
    let request = unsafe {
        QLThumbnailGenerationRequest::initWithFileAtURL_size_scale_representationTypes(
            QLThumbnailGenerationRequest::alloc(),
            &url,
            size,
            1.0,
            QLThumbnailGenerationRequestRepresentationTypes::Thumbnail,
        )
    };
    let (sender, receiver) = mpsc::sync_channel(1);
    let handler = RcBlock::new(move |representation: *mut QLThumbnailRepresentation, _: *mut NSError| {
        // SAFETY: Quick Look passes a valid representation, or null when it has none
        let png = unsafe { representation.as_ref() }.and_then(|representation| autoreleasepool(|_| png_of(representation)));
        let _ = sender.send(png);
    });
    // SAFETY: the handler has the signature Quick Look expects
    unsafe { QLThumbnailGenerator::sharedGenerator().generateBestRepresentationForRequest_completionHandler(&request, &handler) };
    receiver.recv().ok().flatten()
}

fn png_of(representation: &QLThumbnailRepresentation) -> Option<Vec<u8>> {
    // SAFETY: a representation of the Thumbnail type always has an image
    let tiff = unsafe { representation.NSImage() }.TIFFRepresentation()?;
    let bitmap = NSBitmapImageRep::imageRepWithData(&tiff)?;
    // SAFETY: an empty dictionary is valid properties
    let png = unsafe { bitmap.representationUsingType_properties(NSBitmapImageFileType::PNG, &NSDictionary::new()) }?;
    Some(png.to_vec())
}
