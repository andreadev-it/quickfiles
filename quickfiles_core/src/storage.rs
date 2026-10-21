//! The places files are read from: the user's computer, and later remote
//! ones (SFTP, FTP...). Every storage gives the content of a folder as
//! `QuickItem`s, whatever its source.

mod local;

use std::path::Path;
use crate::files::{LoadDirError, QuickItem};

pub use local::LocalFs;

pub trait Storage {
    /// The items of the folder at `path`, unsorted.
    fn list_dir(&self, path: &Path) -> Result<Vec<QuickItem>, LoadDirError>;
}
