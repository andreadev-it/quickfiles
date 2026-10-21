use std::path::{Path, PathBuf};
use gpui::{App, AppContext, Context, Entity, EventEmitter};
use quickfiles_core::files::{LoadDirError, QuickItem};
use crate::daemon::{self, ListDirResult};

pub enum FolderContent {
    /// Not read yet: with the daemon, while waiting for its answer
    Loading,
    /// The items in the order they were read, not sorted for display
    Loaded(Vec<QuickItem>),
    Failed(LoadDirError),
}

pub enum FolderEvent {
    /// The first content arrived: the panels can restore the selection and scroll they remember
    Loaded,
    /// The content was read again
    Changed,
}

/// The content of a folder on disk. It only holds data: how the items are
/// shown, sort order included, is up to the panels.
pub struct Folder {
    path: PathBuf,
    content: FolderContent,
}

impl EventEmitter<FolderEvent> for Folder {}

impl Folder {
    pub fn path(&self) -> &Path {
        &self.path
    }

    pub fn content(&self) -> &FolderContent {
        &self.content
    }

    /// The loaded items; empty while loading or after an error.
    pub fn items(&self) -> &[QuickItem] {
        match &self.content {
            FolderContent::Loaded(items) => items,
            FolderContent::Loading | FolderContent::Failed(_) => &[],
        }
    }

    pub fn error(&self) -> Option<&LoadDirError> {
        match &self.content {
            FolderContent::Failed(error) => Some(error),
            FolderContent::Loading | FolderContent::Loaded(_) => None,
        }
    }

    fn set_content(&mut self, result: ListDirResult, cx: &mut Context<Self>) {
        let event = match self.content {
            FolderContent::Loading => FolderEvent::Loaded,
            FolderContent::Loaded(_) | FolderContent::Failed(_) => FolderEvent::Changed,
        };
        self.content = match result {
            Ok(items) => FolderContent::Loaded(items),
            Err(error) => FolderContent::Failed(error),
        };
        cx.emit(event);
        cx.notify();
    }
}

/// Reads the folder at `path`: it starts as `Loading`, and emits `Loaded`
/// when the content arrives from the daemon.
pub fn load_folder(path: PathBuf, cx: &mut App) -> Entity<Folder> {
    let folder = cx.new(|_| Folder { path, content: FolderContent::Loading });
    request_content(&folder, cx);
    folder
}

/// Reads the folder again, keeping the current content until the new one
/// arrives; then it emits `Changed`.
pub fn reload_folder(folder: &Entity<Folder>, cx: &mut App) {
    request_content(folder, cx);
}

fn request_content(folder: &Entity<Folder>, cx: &mut App) {
    let path = folder.read(cx).path.clone();
    let folder = folder.downgrade();
    daemon::list_dir(path, move |result, cx| {
        // The folder is gone if no panel shows it anymore
        let _ = folder.update(cx, |folder, cx| folder.set_content(result, cx));
    }, cx);
}
