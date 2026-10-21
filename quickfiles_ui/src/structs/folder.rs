use std::path::{Path, PathBuf};
use gpui::{App, AppContext, Context, Entity};
use quickfiles_core::files::{LoadDirError, QuickItem, load_dir};

/// What is known of the content of a folder.
pub enum FolderContent {
    /// Not read yet: with the daemon, while waiting for its answer
    Loading,
    /// The items in the order they were read, not sorted for display
    Loaded(Vec<QuickItem>),
    Failed(LoadDirError),
}

/// The content of a folder on disk. It only holds data: how the items are
/// shown, sort order included, is up to the panels.
pub struct Folder {
    path: PathBuf,
    content: FolderContent,
}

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

    /// Reads the folder again from disk.
    pub fn reload(&mut self, cx: &mut Context<Self>) {
        self.content = read_content(&self.path);
        cx.notify();
    }
}

/// Reads the folder at `path`. Today the read is synchronous; with the daemon
/// the folder will start as `Loading` and notify when its content arrives.
pub fn load_folder(path: PathBuf, cx: &mut App) -> Entity<Folder> {
    let content = read_content(&path);
    cx.new(|_| Folder { path, content })
}

fn read_content(path: &Path) -> FolderContent {
    match load_dir(path) {
        Ok(items) => FolderContent::Loaded(items),
        Err(error) => FolderContent::Failed(error),
    }
}
