//! The thumbnails the system makes and caches.

use std::path::Path;
use quickfiles_core::files::{Thumbnail, ThumbnailError};
use crate::system;

/// The system's thumbnail of `path`, or the one `make` creates when the system
/// has none; where the programs share their thumbnails, it is then saved.
pub fn thumbnail(path: &Path, make: impl FnOnce() -> Result<Thumbnail, ThumbnailError>) -> Result<Thumbnail, ThumbnailError> {
    system::thumbnails::thumbnail(path, make)
}
