//! The applications as the freedesktop specifications describe them, which
//! all the desktops follow, and the "Open with" dialog of the desktop.

use std::env;
use std::ffi::OsString;
use std::os::unix::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use freedesktop_desktop_entry::DesktopEntry;
use quickfiles_core::files::Thumbnail;
use raw_window_handle::RawWindowHandle;
use xdg::BaseDirectories;
use super::associations::{applications_for, lists};
use super::desktop_entries::{command, installed, languages};
use super::icons::IconFolders;
use super::mime::MimeTypes;
use super::portal;
use crate::apps::{Application, AppsError};

/// How the portals name the window
pub type ParentWindow = String;

pub fn applications(file: &Path) -> Result<Vec<Application>, AppsError> {
    let (data_dirs, languages) = (data_dirs(), languages());
    let mimes = MimeTypes::read(&data_dirs);
    let entries = installed(&data_dirs, &languages);
    let name = file.file_name().unwrap_or_default().to_string_lossy();
    let (default, mut found) = applications_for(&mimes.of_name(&name), &mimes, &lists(&config_dirs(), &data_dirs), &entries);
    if found.is_empty() {
        found = entries.iter().filter(|entry| !entry.no_display() && opens_files(entry)).collect();
    }
    Ok(found.into_iter().map(|entry| Application {
        id: entry.id().to_string(),
        name: entry.name(&languages).unwrap_or_default().into_owned(),
        is_default: default == Some(entry),
        icon: entry.icon().map(str::to_string),
    }).collect())
}

/// The folders of the applications, the icons and the MIME types: the user's
/// one first, as it has the last word.
fn data_dirs() -> Vec<PathBuf> {
    let base = BaseDirectories::new();
    base.get_data_home().into_iter().chain(base.get_data_dirs()).collect()
}

/// The folders of the settings, the user's one first.
fn config_dirs() -> Vec<PathBuf> {
    let base = BaseDirectories::new();
    base.get_config_home().into_iter().chain(base.get_config_dirs()).collect()
}

/// The addresses, like those of the web, are among the types too.
fn opens_files(entry: &DesktopEntry) -> bool {
    entry.mime_type().is_some_and(|types| types.iter().any(|mime| !mime.is_empty() && !mime.starts_with("x-scheme-handler/")))
}

pub fn load_icons(apps: &[Application], side: u32, mut on_icon: impl FnMut(&Application, Thumbnail)) -> Result<(), AppsError> {
    let folders = IconFolders::find(env::home_dir().as_deref(), &data_dirs());
    for app in apps {
        match app.icon.as_deref().and_then(|icon| folders.load(icon, side)) {
            Some(icon) => on_icon(app, icon),
            None => log::debug!("No icon for {}", app.name),
        }
    }
    Ok(())
}

pub fn open(files: &[PathBuf], app: &Application) -> Result<(), AppsError> {
    let languages = languages();
    let entry = installed(&data_dirs(), &languages)
        .into_iter()
        .find(|entry| entry.id() == app.id)
        .ok_or_else(|| AppsError::NotFound(app.name.clone()))?;
    let folder = entry.path().map(Path::new).filter(|folder| folder.is_dir());
    for file in files {
        start(&command(&entry, file, &languages).unwrap_or_default(), folder)?;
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
