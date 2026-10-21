//! The items of a folder, as read from disk.

use std::borrow::Cow;
use std::fs::{self, DirEntry};
use std::io::{self, ErrorKind};
use std::path::{Path, PathBuf};
use std::time::SystemTime;
use thiserror::Error;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ItemType {
    File,
    Directory
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct QuickItem {
    /// Full path of the item
    pub path: PathBuf,
    pub item_type: ItemType,
    /// Size in bytes; for folders it is not the size of their content
    pub size: u64,
    pub modified: Option<SystemTime>,
    /// Not every filesystem provides it
    pub created: Option<SystemTime>,
}

impl QuickItem {
    /// Last component of the path; empty for paths without one (like "/")
    pub fn file_name(&self) -> Cow<'_, str> {
        self.path.file_name().map(|name| name.to_string_lossy()).unwrap_or_default()
    }

    /// Extension of the file name, empty when missing
    pub fn extension(&self) -> Cow<'_, str> {
        self.path.extension().map(|ext| ext.to_string_lossy()).unwrap_or_default()
    }

    pub fn is_dir(&self) -> bool {
        self.item_type == ItemType::Directory
    }
    
    pub fn is_file(&self) -> bool {
        self.item_type == ItemType::File
    }
}

impl From<DirEntry> for QuickItem {
    /// Unreadable metadata leave the item as an empty file without dates.
    fn from(value: DirEntry) -> Self {
        let metadata = value.metadata().ok();
        let is_dir = metadata.as_ref().is_some_and(|meta| meta.is_dir());
        Self {
            path: value.path(),
            item_type: if is_dir { ItemType::Directory } else { ItemType::File },
            size: metadata.as_ref().map(|meta| meta.len()).unwrap_or_default(),
            modified: metadata.as_ref().and_then(|meta| meta.modified().ok()),
            created: metadata.as_ref().and_then(|meta| meta.created().ok()),
        }
    }
}

#[derive(Debug, Error)]
pub enum LoadDirError {
    #[error("Permission denied")]
    PermissionDenied,
    #[error("Not found")]
    NotFound,
    #[error("Not a directory")]
    NotADirectory,
    #[error("{0}")]
    Io(io::Error)
}

impl From<io::Error> for LoadDirError {
    fn from(e: io::Error) -> Self {
        match e.kind() {
            ErrorKind::PermissionDenied => Self::PermissionDenied,
            ErrorKind::NotFound => Self::NotFound,
            ErrorKind::NotADirectory => Self::NotADirectory,
            _ => Self::Io(e)
        }
    }
}

/// Reads the content of a directory, unsorted: see `sort_items`.
/// Entries that cannot be read are skipped, so that a single bad entry
/// doesn't prevent the rest of the folder from being shown.
pub fn load_dir(path: &Path) -> Result<Vec<QuickItem>, LoadDirError> {
    Ok(fs::read_dir(path)?
        .filter_map(|entry| entry.ok())
        .map(QuickItem::from)
        .collect())
}
