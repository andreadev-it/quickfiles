//! The applications as the freedesktop specifications describe them, which
//! all the desktops follow, and the "Open with" dialog of the desktop.

use std::ffi::OsString;
use std::os::unix::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use quickfiles_core::files::Thumbnail;
use raw_window_handle::RawWindowHandle;
use super::associations::{Associations, applications_for};
use super::desktop_entries::{DesktopEntry, installed};
use super::environment::{config_dirs, data_dirs, desktops, home_folder};
use super::icons::IconFolders;
use super::mime::MimeTypes;
use super::portal;
use crate::apps::{Application, AppsError};

/// How the portals name the window
pub type ParentWindow = String;

pub fn applications(file: &Path) -> Result<Vec<Application>, AppsError> {
    let data_dirs = data_dirs();
    let mimes = MimeTypes::read(&data_dirs);
    let associations = Associations::read_all(&config_dirs(), &data_dirs, &desktops(), &mimes);
    let entries = installed(&data_dirs);
    let name = file.file_name().unwrap_or_default().to_string_lossy();
    let (default, mut found) = applications_for(&mimes.of_name(&name), &mimes, &associations, &entries);
    if found.is_empty() {
        found = entries.iter().filter(|entry| !entry.no_display && opens_files(entry)).collect();
    }
    Ok(found.into_iter().map(|entry| Application {
        id: entry.id.clone(),
        name: entry.name.clone(),
        is_default: default.is_some_and(|default| default.id == entry.id),
        icon: entry.icon.clone(),
    }).collect())
}

/// The addresses, like those of the web, are among the types too.
fn opens_files(entry: &DesktopEntry) -> bool {
    entry.mime_types.iter().any(|mime| !mime.starts_with("x-scheme-handler/"))
}

pub fn load_icons(apps: &[Application], side: u32, mut on_icon: impl FnMut(&Application, Thumbnail)) -> Result<(), AppsError> {
    let folders = IconFolders::find(home_folder().as_deref(), &data_dirs());
    for app in apps {
        match app.icon.as_deref().and_then(|icon| folders.load(icon, side)) {
            Some(icon) => on_icon(app, icon),
            None => log::debug!("No icon for {}", app.name),
        }
    }
    Ok(())
}

pub fn open(files: &[PathBuf], app: &Application) -> Result<(), AppsError> {
    let entry = installed(&data_dirs())
        .into_iter()
        .find(|entry| entry.id == app.id)
        .ok_or_else(|| AppsError::NotFound(app.name.clone()))?;
    let folder = entry.folder.as_deref().filter(|folder| folder.is_dir());
    for command in entry.commands(files) {
        start(&command, folder)?;
    }
    Ok(())
}

/// Starts a program that outlives quickfiles.
fn start(command: &[OsString], folder: Option<&Path>) -> Result<(), AppsError> {
    let Some((program, arguments)) = command.split_first() else {
        return Err(AppsError::System("the application has no command".to_string()));
    };
    let mut command = Command::new(program);
    command.args(arguments).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null());
    // Ctrl+C in the terminal quickfiles was started from must not reach it
    command.process_group(0);
    if let Some(folder) = folder {
        command.current_dir(folder);
    }
    let mut child = command.spawn()?;
    // Until someone waits for it, a program that ended stays among the processes
    std::thread::spawn(move || child.wait());
    Ok(())
}

pub fn has_dialog() -> bool {
    portal::is_available()
}

pub fn show_dialog(file: &Path, parent: ParentWindow) -> Result<(), AppsError> {
    portal::choose_application(file, &parent)
}

/// On Wayland a window has no name other programs know: the dialog is shown on its own.
pub fn parent_window(window: Option<RawWindowHandle>) -> ParentWindow {
    match window {
        Some(RawWindowHandle::Xlib(handle)) => format!("x11:{:x}", handle.window),
        Some(RawWindowHandle::Xcb(handle)) => format!("x11:{:x}", handle.window),
        _ => String::new(),
    }
}

impl From<std::io::Error> for AppsError {
    fn from(e: std::io::Error) -> Self {
        Self::System(e.to_string())
    }
}
