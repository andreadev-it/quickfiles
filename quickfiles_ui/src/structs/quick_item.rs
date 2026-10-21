use std::borrow::Cow;
use std::fs::DirEntry;
use std::path::PathBuf;
use std::time::SystemTime;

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
