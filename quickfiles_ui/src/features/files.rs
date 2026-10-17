use std::io::{self, ErrorKind};
use std::{fs, path::Path};
use itertools::Itertools;
use thiserror::Error;
use crate::structs::QuickItem;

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

/// Reads the content of a directory, sorted with folders first.
/// Entries that cannot be read are skipped, so that a single bad entry
/// doesn't prevent the rest of the folder from being shown.
pub fn load_dir(path: &Path) -> Result<Vec<QuickItem>, LoadDirError> {
    Ok(fs::read_dir(path)?
        .filter_map(|entry| entry.ok())
        .map(QuickItem::from)
        .sorted()
        .collect())
}
