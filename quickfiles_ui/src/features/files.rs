use std::io::{self, ErrorKind};
use std::{fs, path::Path};
use std::cmp::Ordering;
use quickfiles_core::config::{SortKey, SortOrder};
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

/// Reads the content of a directory, unsorted: see `sort_items`.
/// Entries that cannot be read are skipped, so that a single bad entry
/// doesn't prevent the rest of the folder from being shown.
pub fn load_dir(path: &Path) -> Result<Vec<QuickItem>, LoadDirError> {
    Ok(fs::read_dir(path)?
        .filter_map(|entry| entry.ok())
        .map(QuickItem::from)
        .collect())
}

/// Sorts `items` by `order`. Ties on the key are broken by name, and
/// `descending` reverses both, but not the folders coming first.
pub fn sort_items(items: &mut [QuickItem], order: &SortOrder) {
    items.sort_by(|a, b| {
        let folders_first = if order.directories_first {
            b.is_dir().cmp(&a.is_dir())
        } else {
            Ordering::Equal
        };
        let by_key = compare_by_key(a, b, order.key).then_with(|| a.file_name().cmp(&b.file_name()));
        folders_first.then(if order.descending { by_key.reverse() } else { by_key })
    });
}

fn compare_by_key(a: &QuickItem, b: &QuickItem, key: SortKey) -> Ordering {
    match key {
        SortKey::Name => Ordering::Equal,
        // Folders have no meaningful size: they come before the files and
        // are left to the name among themselves
        SortKey::Size => match (a.is_dir(), b.is_dir()) {
            (true, true) => Ordering::Equal,
            (true, false) => Ordering::Less,
            (false, true) => Ordering::Greater,
            (false, false) => a.size.cmp(&b.size),
        },
        SortKey::Modified => a.modified.cmp(&b.modified),
        SortKey::Created => a.created.cmp(&b.created),
        SortKey::Extension => a.extension().cmp(&b.extension()),
    }
}
