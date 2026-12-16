//! Thumbnails from the Windows Shell, which keeps them in the cache of Explorer.

use std::fs;
use std::path::Path;
use windows::Win32::System::Com::COINIT_MULTITHREADED;
use quickfiles_core::files::{FileOpError, THUMBNAIL_SIZE, Thumbnail, ThumbnailError};
use super::com::Com;
use super::shell_image::{ShellImage, shell_image};

/// The Shell's thumbnail, or the one `make` creates for the images it can't read.
pub fn thumbnail(path: &Path, make: impl FnOnce() -> Result<Thumbnail, ThumbnailError>) -> Result<Thumbnail, ThumbnailError> {
    match shell_thumbnail(path) {
        Err(ThumbnailError::UnsupportedFormat) => make(),
        result => result,
    }
}

fn shell_thumbnail(path: &Path) -> Result<Thumbnail, ThumbnailError> {
    let path = std::path::absolute(path).map_err(FileOpError::from)?;
    // The Shell would only say that it has no thumbnail
    fs::metadata(&path).map_err(FileOpError::from)?;
    let _com = Com::init(COINIT_MULTITHREADED).map_err(|e| FileOpError::Io(e.message()))?;
    shell_image(&path, THUMBNAIL_SIZE, ShellImage::Thumbnail)
}
