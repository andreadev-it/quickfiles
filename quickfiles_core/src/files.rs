use std::borrow::Cow;
use std::io::{self, ErrorKind};
use std::path::PathBuf;
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use thiserror::Error;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum ItemType {
    File,
    Directory
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct QuickItem {
    /// Full path of the item
    #[serde(with = "crate::paths::native")]
    pub path: PathBuf,
    pub item_type: ItemType,
    /// Size in bytes; for folders it is not the size of their content
    pub size: u64,
    // Microseconds reach any year; some files have dates before 1970, or far ahead
    #[serde(with = "chrono::serde::ts_microseconds_option")]
    pub modified: Option<DateTime<Utc>>,
    /// Not every filesystem provides it
    #[serde(with = "chrono::serde::ts_microseconds_option")]
    pub created: Option<DateTime<Utc>>,
    /// As the system means it: a name starting with a dot on Unix, an attribute on Windows
    pub hidden: bool,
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

/// Who owns an item and who may use it, read only when asked for one item.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ItemDetails {
    /// The user's name, or their id when the system has no name for it
    pub owner: Option<String>,
    /// Only on Unix: on Windows a file's group means nothing to its users
    pub group: Option<String>,
    /// Unix mode with the type bits, as `st_mode`; Windows has ACLs instead
    pub mode: Option<u32>,
}

#[derive(Debug, Error, Serialize, Deserialize)]
pub enum LoadDirError {
    #[error("Permission denied")]
    PermissionDenied,
    #[error("Not found")]
    NotFound,
    #[error("Not a directory")]
    NotADirectory,
    /// Any other error, as its message: an `io::Error` can't cross the daemon's socket
    #[error("{0}")]
    Io(String)
}

impl From<io::Error> for LoadDirError {
    fn from(e: io::Error) -> Self {
        match e.kind() {
            ErrorKind::PermissionDenied => Self::PermissionDenied,
            ErrorKind::NotFound => Self::NotFound,
            ErrorKind::NotADirectory => Self::NotADirectory,
            _ => Self::Io(e.to_string())
        }
    }
}

/// Why moving, copying, creating or deleting an item failed.
#[derive(Debug, Error, PartialEq, Serialize, Deserialize)]
pub enum FileOpError {
    #[error("Permission denied")]
    PermissionDenied,
    #[error("Not found")]
    NotFound,
    /// For a move or a copy, only when the request didn't ask to overwrite: the UI can ask the user and retry
    #[error("Already exists")]
    AlreadyExists,
    #[error("Can't copy or move a folder inside itself")]
    DestinationInsideSource,
    #[error("Invalid name: {0:?}")]
    InvalidName(String),
    /// Any other error, as its message: an `io::Error` can't cross the daemon's socket
    #[error("{0}")]
    Io(String)
}

impl From<io::Error> for FileOpError {
    fn from(e: io::Error) -> Self {
        match e.kind() {
            ErrorKind::PermissionDenied => Self::PermissionDenied,
            ErrorKind::NotFound => Self::NotFound,
            ErrorKind::AlreadyExists => Self::AlreadyExists,
            _ => Self::Io(e.to_string())
        }
    }
}

/// The longest side of a thumbnail, as the "x-large" size of the freedesktop thumbnail cache.
pub const THUMBNAIL_SIZE: u32 = 512;

/// An image reduced to fit in `THUMBNAIL_SIZE`, as RGBA pixels row by row.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Thumbnail {
    pub width: u32,
    pub height: u32,
    pub rgba: Vec<u8>,
}

#[derive(Debug, Error, PartialEq, Serialize, Deserialize)]
pub enum ThumbnailError {
    #[error(transparent)]
    File(#[from] FileOpError),
    #[error("Unsupported image format")]
    UnsupportedFormat,
    #[error("Image too large to decode")]
    TooLarge,
    #[error("Invalid image: {0}")]
    InvalidImage(String),
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn times_before_1970_survive_the_protocol() {
        let item = QuickItem {
            path: PathBuf::from("/old"),
            item_type: ItemType::Directory,
            size: 0,
            modified: DateTime::from_timestamp(-2_785_708_037, 145_224_000),
            created: DateTime::from_timestamp(5, 6_000),
            hidden: false,
        };
        let bytes = postcard::to_stdvec(&item).unwrap();
        assert_eq!(postcard::from_bytes::<QuickItem>(&bytes).unwrap(), item);
    }
}
