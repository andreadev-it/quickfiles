use std::borrow::Cow;
use std::fs::DirEntry;
use std::path::PathBuf;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ItemType {
    File,
    Directory
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct QuickItem {
    /// Full path of the item
    pub path: PathBuf,
    pub item_type: ItemType
}

impl QuickItem {
    /// Last component of the path; empty for paths without one (like "/")
    pub fn file_name(&self) -> Cow<'_, str> {
        self.path.file_name().map(|name| name.to_string_lossy()).unwrap_or_default()
    }

    pub fn is_dir(&self) -> bool {
        self.item_type == ItemType::Directory
    }
    
    pub fn is_file(&self) -> bool {
        self.item_type == ItemType::File
    }
}

impl From<DirEntry> for QuickItem {
    fn from(value: DirEntry) -> Self {
        Self {
            path: value.path(),
            item_type: match value.metadata().map(|meta| meta.is_dir()).unwrap_or(false) {
                true => ItemType::Directory,
                false => ItemType::File
            }
        }
    }
}

impl PartialOrd for QuickItem {
    fn partial_cmp(&self, other: &Self) -> Option<std::cmp::Ordering> {
        Some(self.cmp(other))
    }
}

impl Ord for QuickItem {
    fn cmp(&self, other: &Self) -> std::cmp::Ordering {
        let self_is_dir = self.is_dir();
        let other_is_dir = other.is_dir();
        
        if self_is_dir && !other_is_dir {
            return std::cmp::Ordering::Less;
        } else if !self_is_dir && other_is_dir {
            return std::cmp::Ordering::Greater;
        }
        
        self.file_name().cmp(&other.file_name())
    }
}
