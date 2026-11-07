use std::ffi::OsStr;
use chrono::DateTime;
use std::fs::{self, DirEntry, File, Metadata};
use std::io::{BufRead, BufReader, ErrorKind, Seek};
use std::path::{Path, PathBuf};
use crate::files::{FileOpError, ItemDetails, ItemType, LoadDirError, QuickItem};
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

    fn move_item(&self, from: &Path, to: &Path, overwrite: bool) -> Result<(), FileOpError> {
        if same_item(from, to) {
            // Only the case of the name changes, on a file system that ignores it
            return Ok(fs::rename(from, to)?);
        }
        check_not_inside(from, to)?;
        clear_destination(to, overwrite)?;
        match fs::rename(from, to) {
            Err(e) if e.kind() == ErrorKind::CrossesDevices => {
                copy_item(from, to)?;
                remove_item(from)
            }
            result => Ok(result?),
        }
    }

    fn copy(&self, from: &Path, to: &Path, overwrite: bool) -> Result<(), FileOpError> {
        check_not_inside(from, to)?;
        clear_destination(to, overwrite)?;
        copy_item(from, to)
    }

    fn create_item(&self, base_folder: &Path, new_path: &Path, is_dir: bool) -> Result<(), FileOpError> {
        if !fs::metadata(base_folder)?.is_dir() {
            return Err(FileOpError::NotFound);
        }
        let path = base_folder.join(new_path);
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent)?;
        }
        if is_dir {
            fs::create_dir(&path)?;
        } else {
            File::create_new(&path)?;
        }
        Ok(())
    }

    fn trash(&self, path: &Path) -> Result<(), FileOpError> {
        // The trash crate's errors don't tell a missing item apart
        fs::symlink_metadata(path)?;
        trash::delete(path).map_err(|e| FileOpError::Io(e.to_string()))
    }

    fn delete(&self, path: &Path) -> Result<(), FileOpError> {
        remove_item(path)
    }

    fn open_file(&self, path: &Path) -> Result<impl BufRead + Seek, FileOpError> {
        Ok(BufReader::new(File::open(path)?))
    }

    fn inspect_item(&self, path: &Path) -> Result<ItemDetails, FileOpError> {
        item_details(path)
    }
}

#[cfg(unix)]
fn item_details(path: &Path) -> Result<ItemDetails, FileOpError> {
    use std::os::unix::fs::MetadataExt;
    let metadata = fs::symlink_metadata(path)?;
    let uid = metadata.uid();
    let gid = metadata.gid();
    Ok(ItemDetails {
        owner: Some(uzers::get_user_by_uid(uid)
            .map(|user| user.name().to_string_lossy().into_owned())
            .unwrap_or_else(|| uid.to_string())),
        group: Some(uzers::get_group_by_gid(gid)
            .map(|group| group.name().to_string_lossy().into_owned())
            .unwrap_or_else(|| gid.to_string())),
        mode: Some(metadata.mode()),
    })
}

#[cfg(windows)]
fn item_details(path: &Path) -> Result<ItemDetails, FileOpError> {
    // Also tells a missing item apart, which the security calls don't
    fs::symlink_metadata(path)?;
    Ok(ItemDetails { owner: None, group: None, mode: None })
}

/// Unreadable metadata leave the item as an empty file without dates.
fn item_from_entry(entry: DirEntry) -> QuickItem {
    let metadata = entry.metadata().ok();
    let is_dir = metadata.as_ref().is_some_and(|meta| meta.is_dir());
    QuickItem {
        path: entry.path(),
        item_type: if is_dir { ItemType::Directory } else { ItemType::File },
        size: metadata.as_ref().map(|meta| meta.len()).unwrap_or_default(),
        modified: metadata.as_ref().and_then(|meta| meta.modified().ok()).map(DateTime::from),
        created: metadata.as_ref().and_then(|meta| meta.created().ok()).map(DateTime::from),
        hidden: is_hidden(&entry.file_name(), metadata.as_ref()),
    }
}

/// On Windows only the hidden attribute counts: a leading dot means nothing there.
#[cfg(windows)]
fn is_hidden(_: &OsStr, metadata: Option<&Metadata>) -> bool {
    use std::os::windows::fs::MetadataExt;
    const FILE_ATTRIBUTE_HIDDEN: u32 = 0x2;
    metadata.is_some_and(|metadata| metadata.file_attributes() & FILE_ATTRIBUTE_HIDDEN != 0)
}

/// A leading dot, or the flag set by `chflags hidden`.
#[cfg(target_os = "macos")]
fn is_hidden(name: &OsStr, metadata: Option<&Metadata>) -> bool {
    use std::os::macos::fs::MetadataExt;
    const UF_HIDDEN: u32 = 0x8000;
    name.as_encoded_bytes().starts_with(b".") || metadata.is_some_and(|metadata| metadata.st_flags() & UF_HIDDEN != 0)
}

#[cfg(not(any(windows, target_os = "macos")))]
fn is_hidden(name: &OsStr, _: Option<&Metadata>) -> bool {
    name.as_encoded_bytes().starts_with(b".")
}

fn same_item(a: &Path, b: &Path) -> bool {
    matches!((a.canonicalize(), b.canonicalize()), (Ok(a), Ok(b)) if a == b)
}

/// Overwriting `from` itself, or copying a folder into its own content, would
/// destroy the source or never end.
fn check_not_inside(from: &Path, to: &Path) -> Result<(), FileOpError> {
    let from = from.canonicalize()?;
    // A destination whose folder is missing fails later, with its own error
    let Some(to) = canonical_destination(to) else {
        return Ok(());
    };
    if to.starts_with(&from) {
        return Err(FileOpError::DestinationInsideSource);
    }
    Ok(())
}

/// `to` may not exist yet: only its parent can be resolved.
fn canonical_destination(to: &Path) -> Option<PathBuf> {
    let parent = match to.parent() {
        Some(parent) if !parent.as_os_str().is_empty() => parent.canonicalize().ok()?,
        _ => std::env::current_dir().ok()?,
    };
    Some(parent.join(to.file_name()?))
}

fn clear_destination(to: &Path, overwrite: bool) -> Result<(), FileOpError> {
    // symlink_metadata also sees broken links, which exists() reports as missing
    if fs::symlink_metadata(to).is_err() {
        return Ok(());
    }
    if !overwrite {
        return Err(FileOpError::AlreadyExists);
    }
    remove_item(to)
}

/// A link is removed, never the item it points to.
fn remove_item(path: &Path) -> Result<(), FileOpError> {
    if fs::symlink_metadata(path)?.is_dir() {
        fs::remove_dir_all(path)?;
    } else {
        fs::remove_file(path)?;
    }
    Ok(())
}

/// Links are copied as links, without following them, where the system allows it.
fn copy_item(from: &Path, to: &Path) -> Result<(), FileOpError> {
    #[cfg(unix)]
    if fs::symlink_metadata(from)?.is_symlink() {
        std::os::unix::fs::symlink(fs::read_link(from)?, to)?;
        return Ok(());
    }
    // Elsewhere creating links needs privileges the user may lack: the copy gets their content
    if fs::metadata(from)?.is_dir() {
        fs::create_dir(to)?;
        for entry in fs::read_dir(from)? {
            let entry = entry?;
            copy_item(&entry.path(), &to.join(entry.file_name()))?;
        }
    } else {
        fs::copy(from, to)?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// An empty folder, removed when dropped.
    struct TestDir(PathBuf);

    impl TestDir {
        fn new(test: &str) -> Self {
            let path = std::env::temp_dir().join(format!("quickfiles-local-{}-{test}", std::process::id()));
            let _ = fs::remove_dir_all(&path);
            fs::create_dir_all(&path).unwrap();
            Self(path)
        }
    }

    impl Drop for TestDir {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn existing_destinations_are_replaced_only_when_asked() {
        let dir = TestDir::new("overwrite");
        let (a, b) = (dir.0.join("a"), dir.0.join("b"));
        fs::write(&a, "a").unwrap();
        fs::write(&b, "b").unwrap();

        assert_eq!(LocalFs.move_item(&a, &b, false), Err(FileOpError::AlreadyExists));
        assert_eq!(LocalFs.copy(&a, &b, false), Err(FileOpError::AlreadyExists));
        assert_eq!(LocalFs.create_item(&dir.0, Path::new("b"), false), Err(FileOpError::AlreadyExists));
        assert_eq!(fs::read_to_string(&b).unwrap(), "b");

        LocalFs.move_item(&a, &b, true).unwrap();
        assert!(!a.exists());
        assert_eq!(fs::read_to_string(&b).unwrap(), "a");
    }

    #[test]
    fn folders_are_copied_and_deleted_with_their_content() {
        let dir = TestDir::new("folders");
        let (source, copy) = (dir.0.join("source"), dir.0.join("copy"));
        fs::create_dir_all(source.join("inner")).unwrap();
        fs::write(source.join("inner/file"), "content").unwrap();

        LocalFs.copy(&source, &copy, false).unwrap();
        assert_eq!(fs::read_to_string(copy.join("inner/file")).unwrap(), "content");

        LocalFs.delete(&copy).unwrap();
        assert!(!copy.exists());
        assert!(source.join("inner/file").exists());
    }

    #[test]
    fn a_folder_is_not_copied_or_moved_inside_itself() {
        let dir = TestDir::new("inside");
        let source = dir.0.join("source");
        fs::create_dir(&source).unwrap();

        let inside = source.join("copy");
        assert_eq!(LocalFs.copy(&source, &inside, false), Err(FileOpError::DestinationInsideSource));
        assert_eq!(LocalFs.move_item(&source, &inside, false), Err(FileOpError::DestinationInsideSource));
        assert_eq!(LocalFs.copy(&source, &source, true), Err(FileOpError::DestinationInsideSource));
        assert!(source.exists());
    }

    #[test]
    fn moving_onto_itself_changes_nothing() {
        let dir = TestDir::new("same");
        let file = dir.0.join("file");
        fs::write(&file, "content").unwrap();

        LocalFs.move_item(&file, &file, true).unwrap();
        assert_eq!(fs::read_to_string(&file).unwrap(), "content");
    }

    #[cfg(unix)]
    #[test]
    fn links_are_copied_and_deleted_without_following_them() {
        let dir = TestDir::new("links");
        let (target, link, copy) = (dir.0.join("target"), dir.0.join("link"), dir.0.join("copy"));
        fs::create_dir(&target).unwrap();
        fs::write(target.join("file"), "content").unwrap();
        std::os::unix::fs::symlink(&target, &link).unwrap();

        LocalFs.copy(&link, &copy, false).unwrap();
        assert!(fs::symlink_metadata(&copy).unwrap().is_symlink());

        LocalFs.delete(&link).unwrap();
        assert!(target.join("file").exists());
    }

    #[test]
    fn missing_items_are_reported() {
        let dir = TestDir::new("missing");
        let missing = dir.0.join("missing");
        assert_eq!(LocalFs.delete(&missing), Err(FileOpError::NotFound));
        assert_eq!(LocalFs.trash(&missing), Err(FileOpError::NotFound));
        assert_eq!(LocalFs.move_item(&missing, &dir.0.join("to"), false), Err(FileOpError::NotFound));
    }
}
