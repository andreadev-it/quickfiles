//! Not here yet.

use std::path::{Path, PathBuf};
use quickfiles_core::files::Thumbnail;
use raw_window_handle::RawWindowHandle;
use crate::apps::{Application, AppsError};

pub type ParentWindow = ();

fn not_yet() -> AppsError {
    AppsError::System("not available on this system yet".to_string())
}

pub fn applications(_: &Path) -> Result<Vec<Application>, AppsError> {
    Err(not_yet())
}

pub fn load_icons(_: &[Application], _: u32, _: impl FnMut(&Application, Thumbnail)) -> Result<(), AppsError> {
    Err(not_yet())
}

pub fn open(_: &[PathBuf], _: &Application) -> Result<(), AppsError> {
    Err(not_yet())
}

pub fn has_dialog() -> bool {
    false
}

pub fn show_dialog(_: &Path, _: ParentWindow) -> Result<(), AppsError> {
    Err(not_yet())
}

pub fn parent_window(_: Option<RawWindowHandle>) -> ParentWindow {}
