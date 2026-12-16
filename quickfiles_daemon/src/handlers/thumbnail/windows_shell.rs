//! Thumbnails from the Windows Shell, which keeps them in the cache of Explorer.

use std::fs;
use std::path::Path;
use windows::Win32::System::Com::{COINIT_MULTITHREADED, CoInitializeEx, CoUninitialize};
use quickfiles_core::files::{FileOpError, THUMBNAIL_SIZE, Thumbnail, ThumbnailError};
use quickfiles_core::shell_image::{ShellImage, shell_image};

pub fn thumbnail(path: &Path) -> Result<Thumbnail, ThumbnailError> {
    let path = std::path::absolute(path).map_err(FileOpError::from)?;
    // The Shell would only say that it has no thumbnail
    fs::metadata(&path).map_err(FileOpError::from)?;
    let _com = Com::init()?;
    shell_image(&path, THUMBNAIL_SIZE, ShellImage::Thumbnail)
}

/// Keeps COM initialized on this thread while the Shell is used.
struct Com;

impl Com {
    fn init() -> Result<Self, ThumbnailError> {
        // SAFETY: matched by CoUninitialize when dropped
        unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) }
            .ok()
            .map_err(|e| FileOpError::Io(e.message()))?;
        Ok(Self)
    }
}

impl Drop for Com {
    fn drop(&mut self) {
        // SAFETY: COM was initialized by `init`
        unsafe { CoUninitialize() };
    }
}
