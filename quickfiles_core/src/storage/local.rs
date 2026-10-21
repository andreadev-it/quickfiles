use std::fs::{self, DirEntry};
use std::path::Path;
use crate::files::{ItemType, LoadDirError, QuickItem};
use super::Storage;

/// The file systems mounted on the user's computer.
pub struct LocalFs;

impl Storage for LocalFs {
    fn list_dir(&self, path: &Path) -> Result<Vec<QuickItem>, LoadDirError> {
        // A single unreadable entry doesn't hide the rest of the folder
        Ok(fs::read_dir(path)?
            .filter_map(|entry| entry.ok())
            .map(item_from_entry)
            .collect())
    }
}

/// Unreadable metadata leave the item as an empty file without dates.
fn item_from_entry(entry: DirEntry) -> QuickItem {
    let metadata = entry.metadata().ok();
    let is_dir = metadata.as_ref().is_some_and(|meta| meta.is_dir());
    QuickItem {
        path: entry.path(),
        item_type: if is_dir { ItemType::Directory } else { ItemType::File },
        size: metadata.as_ref().map(|meta| meta.len()).unwrap_or_default(),
        modified: metadata.as_ref().and_then(|meta| meta.modified().ok()),
        created: metadata.as_ref().and_then(|meta| meta.created().ok()),
    }
}
