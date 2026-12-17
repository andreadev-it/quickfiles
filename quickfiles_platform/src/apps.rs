//! The applications that open a file. These functions block, some for as long
//! as a dialog is open: call them from a thread made for it, as on Windows
//! they need to set it up.

use std::path::Path;
use quickfiles_core::files::Thumbnail;
use raw_window_handle::HasWindowHandle;
use crate::system;

#[derive(Debug, thiserror::Error)]
pub enum AppsError {
    #[error("{0} is no longer available")]
    NotFound(String),
    #[error("the system has no dialog to choose the application")]
    NoDialog,
    /// Any other error, as the system's message
    #[error("{0}")]
    System(String),
}

/// An application that can open a file.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Application {
    /// How the system tells it apart
    pub id: String,
    pub name: String,
    /// Whether the system opens the file with it
    pub is_default: bool,
    /// Where the system keeps its icon
    pub(crate) icon: Option<String>,
}

/// Whether the system has a dialog to choose the application in. On Linux it
/// depends on the desktop: only opening it can tell.
pub const HAS_DIALOG: bool = system::apps::HAS_DIALOG;

/// The applications for the type of `file`, the default one first. For a type
/// without any, all those that open some type of file, by name.
pub fn applications(file: &Path) -> Result<Vec<Application>, AppsError> {
    let mut apps = system::apps::applications(file)?;
    // Stable: the others stay in the order of the system
    apps.sort_by_key(|app| !app.is_default);
    Ok(apps)
}

/// Passes to `on_icon` the icon of each application that has one, to fit in a
/// square of `side` pixels.
pub fn load_icons(apps: &[Application], side: u32, mut on_icon: impl FnMut(&Application, Thumbnail)) -> Result<(), AppsError> {
    let load_icon = system::apps::icon_loader(side)?;
    for app in apps {
        match load_icon(app) {
            Some(icon) => on_icon(app, icon),
            None => log::debug!("No icon for {}", app.name),
        }
    }
    Ok(())
}

/// Opens `file` with `app`, one of those listed for it.
pub fn open(file: &Path, app: &Application) -> Result<(), AppsError> {
    system::apps::open(file, app)
}

/// Lets the user choose the application in the system's dialog, which then
/// opens the file. It returns when the dialog is closed.
pub fn show_dialog(file: &Path, parent: ParentWindow) -> Result<(), AppsError> {
    system::apps::show_dialog(file, parent.0)
}

/// The window the system's dialog belongs to, in a form that can go to another thread.
pub struct ParentWindow(system::apps::ParentWindow);

impl ParentWindow {
    pub fn new(window: &impl HasWindowHandle) -> Self {
        Self(system::apps::parent_window(window.window_handle().ok().map(|handle| handle.as_raw())))
    }
}
