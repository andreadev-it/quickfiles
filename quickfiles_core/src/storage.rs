//! The places files are read from: the user's computer, and later remote
//! ones (SFTP, FTP...). Every storage gives the content of a folder as
//! `QuickItem`s, whatever its source.

mod local;

use std::io::{BufRead, Seek};
use std::path::Path;
use crate::files::{FileOpError, ItemDetails, LoadDirError, QuickItem, WalkOptions, WalkedItem};

pub use local::LocalFs;

pub trait Storage {
    /// The items of the folder at `path`, unsorted.
    fn list_dir(&self, path: &Path) -> Result<Vec<QuickItem>, LoadDirError>;

    /// Finds the items of the folder at `root` and of all its subfolders, as
    /// `options` says, handing them to `on_items` in batches while it goes on,
    /// in no particular order. The walk stops early when `on_items` returns false.
    /// Returns whether the walk stopped at `options.max_items`.
    /// Unreadable subfolders are skipped: only a `root` that can't be read is an error.
    fn walk(&self, root: &Path, options: &WalkOptions, on_items: &(dyn Fn(Vec<WalkedItem>) -> bool + Sync)) -> Result<bool, LoadDirError>;

    /// Moves or renames a file or folder. Without `overwrite` an existing `to` is an error.
    /// When the content has to be copied, like to another disk, `on_file_copied` is called as by `copy`.
    fn move_item(&self, from: &Path, to: &Path, overwrite: bool, on_file_copied: &dyn Fn()) -> Result<(), FileOpError>;

    /// Copies a file, or a folder with all its content. Without `overwrite` an existing `to` is an error.
    /// `on_file_copied` is called after each file, link included.
    fn copy(&self, from: &Path, to: &Path, overwrite: bool, on_file_copied: &dyn Fn()) -> Result<(), FileOpError>;

    /// How many files copying `path` copies: the item itself, or what a folder holds; links count as files.
    /// What can't be read counts as nothing.
    fn count_files(&self, path: &Path) -> u64;

    /// Whether moving `from` to `to` only renames it, without copying the content.
    fn moves_by_renaming(&self, from: &Path, to: &Path) -> bool;

    /// Creates an empty file, or a folder when `is_dir`, at `relative` inside
    /// `folder`, with the folders before it that are missing. An existing item
    /// at its place is an error, and so is a missing `folder`.
    fn create_item(&self, base_folder: &Path, new_path: &Path, is_dir: bool) -> Result<(), FileOpError>;

    /// Moves a file or folder to the trash, where the user can recover it.
    fn trash(&self, path: &Path) -> Result<(), FileOpError>;

    /// Deletes a file, or a folder with all its content, for good.
    fn delete(&self, path: &Path) -> Result<(), FileOpError>;

    /// Owner and permissions of the item at `path`; a link is inspected, not its target.
    fn inspect_item(&self, path: &Path) -> Result<ItemDetails, FileOpError>;

    /// The content of the file at `path`, to read.
    fn open_file(&self, path: &Path) -> Result<impl BufRead + Seek, FileOpError>;
}
