//! The places files are read from: the user's computer, and later remote
//! ones (SFTP, FTP...). Every storage gives the content of a folder as
//! `QuickItem`s, whatever its source.

mod local;

use std::path::Path;
use crate::files::{FileOpError, ItemDetails, LoadDirError, QuickItem};

pub use local::LocalFs;

pub trait Storage {
    /// The items of the folder at `path`, unsorted.
    fn list_dir(&self, path: &Path) -> Result<Vec<QuickItem>, LoadDirError>;

    /// Moves or renames a file or folder. Without `overwrite` an existing `to` is an error.
    fn move_item(&self, from: &Path, to: &Path, overwrite: bool) -> Result<(), FileOpError>;

    /// Copies a file, or a folder with all its content. Without `overwrite` an existing `to` is an error.
    fn copy(&self, from: &Path, to: &Path, overwrite: bool) -> Result<(), FileOpError>;

    /// Creates an empty file; an existing item at `path` is an error.
    fn create_file(&self, path: &Path) -> Result<(), FileOpError>;

    /// Moves a file or folder to the trash, where the user can recover it.
    fn trash(&self, path: &Path) -> Result<(), FileOpError>;

    /// Deletes a file, or a folder with all its content, for good.
    fn delete(&self, path: &Path) -> Result<(), FileOpError>;

    /// Owner and permissions of the item at `path`; a link is inspected, not its target.
    fn inspect_item(&self, path: &Path) -> Result<ItemDetails, FileOpError>;
}
