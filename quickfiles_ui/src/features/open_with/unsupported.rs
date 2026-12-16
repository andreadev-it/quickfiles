//! The systems where the applications can't be listed yet.

use std::path::{Path, PathBuf};
use gpui::Window;
use quickfiles_core::files::Thumbnail;
use super::{Application, OpenWithError};

pub const HAS_DIALOG: bool = false;

pub fn applications(_: &Path) -> Result<Vec<Application>, OpenWithError> {
    Err(OpenWithError::Unsupported)
}

pub fn load_icons(_: &[Application], _: u32, _: impl FnMut(&Application, Thumbnail)) -> Result<(), OpenWithError> {
    Err(OpenWithError::Unsupported)
}

pub fn open(_: &[PathBuf], _: &Application) -> Result<(), OpenWithError> {
    Err(OpenWithError::Unsupported)
}

pub fn parent_window(_: &Window) {}

pub fn show_dialog(_: &Path, _: ()) -> Result<(), OpenWithError> {
    Err(OpenWithError::Unsupported)
}
