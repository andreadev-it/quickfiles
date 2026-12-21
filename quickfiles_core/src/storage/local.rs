use std::ffi::OsStr;
use chrono::DateTime;
use std::fs::{self, DirEntry, File, Metadata};
use std::io::{BufReader, BufWriter, ErrorKind, Write};
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::time::{Duration, Instant};
use globset::{GlobBuilder, GlobSet, GlobSetBuilder};
use ignore::{WalkBuilder, WalkState};
use crate::files::{FileOpError, ItemDetails, ItemKind, ItemStat, ItemType, LoadDirError, QuickItem, WalkOptions, WalkedItem};
use super::{FileReader, FileWriter, Storage};

/// A walk hands over what it found when it has this many items...
const WALK_BATCH_SIZE: usize = 2000;
/// ...or when this long has passed since the last batch, so the first items arrive soon.
const WALK_BATCH_INTERVAL: Duration = Duration::from_millis(100);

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

    fn walk(&self, root: &Path, options: &WalkOptions, on_items: &(dyn Fn(Vec<WalkedItem>) -> bool + Sync)) -> Result<bool, LoadDirError> {
        // The walker skips what it can't read, root included: these tell why
        if !fs::metadata(root)?.is_dir() {
            return Err(LoadDirError::NotADirectory);
        }
        fs::read_dir(root)?;

        let WalkOptions { include_hidden, respect_ignore_files, max_items, .. } = *options;
        let excluded = excluded_folders(&options.excluded_folders);
        let walker = WalkBuilder::new(root)
            .standard_filters(false)
            .git_ignore(respect_ignore_files)
            .git_exclude(respect_ignore_files)
            .ignore(respect_ignore_files)
            // A subfolder of a repository follows the repository's ignore files too
            .parents(respect_ignore_files)
            // The walker's own idea of hidden differs from the app's one on Windows
            .hidden(false)
            .filter_entry(move |entry| {
                (include_hidden || !walked_entry_is_hidden(entry)) && !is_excluded_folder(entry, &excluded)
            })
            .build_parallel();

        // The items found since the last batch, and when that batch left
        let pending = Mutex::new((Vec::new(), Instant::now()));
        let found = AtomicUsize::new(0);
        let truncated = AtomicBool::new(false);
        let stopped = AtomicBool::new(false);
        walker.run(|| Box::new(|entry| {
            if stopped.load(Ordering::Relaxed) {
                return WalkState::Quit;
            }
            let Ok(entry) = entry else { return WalkState::Continue };
            // The root itself
            if entry.depth() == 0 {
                return WalkState::Continue;
            }
            if found.fetch_add(1, Ordering::Relaxed) >= max_items {
                truncated.store(true, Ordering::Relaxed);
                return WalkState::Quit;
            }
            let Ok(relative_path) = entry.path().strip_prefix(root) else {
                return WalkState::Continue;
            };
            let is_dir = entry.file_type().is_some_and(|kind| kind.is_dir());
            let item = WalkedItem {
                relative_path: relative_path.to_path_buf(),
                item_type: if is_dir { ItemType::Directory } else { ItemType::File },
            };
            let batch = {
                let mut pending = pending.lock().unwrap_or_else(|e| e.into_inner());
                let (items, since) = &mut *pending;
                items.push(item);
                (items.len() >= WALK_BATCH_SIZE || since.elapsed() >= WALK_BATCH_INTERVAL).then(|| {
                    *since = Instant::now();
                    std::mem::take(items)
                })
            };
            // Handed over outside the lock, so the other threads go on meanwhile
            if batch.is_some_and(|batch| !on_items(batch)) {
                stopped.store(true, Ordering::Relaxed);
                return WalkState::Quit;
            }
            WalkState::Continue
        }));

        let (rest, _) = pending.into_inner().unwrap_or_else(|e| e.into_inner());
        if !rest.is_empty() && !stopped.into_inner() {
            on_items(rest);
        }
        Ok(truncated.into_inner())
    }

    fn move_item(&self, from: &Path, to: &Path, overwrite: bool, on_file_copied: &dyn Fn()) -> Result<(), FileOpError> {
        if same_item(from, to) {
            // Only the case of the name changes, on a file system that ignores it
            return Ok(fs::rename(from, to)?);
        }
        check_not_inside(from, to)?;
        clear_destination(to, overwrite)?;
        match fs::rename(from, to) {
            Err(e) if e.kind() == ErrorKind::CrossesDevices => {
                copy_item(from, to, on_file_copied)?;
                remove_item(from)
            }
            result => Ok(result?),
        }
    }

    fn copy(&self, from: &Path, to: &Path, overwrite: bool, on_file_copied: &dyn Fn()) -> Result<(), FileOpError> {
        check_not_inside(from, to)?;
        clear_destination(to, overwrite)?;
        copy_item(from, to, on_file_copied)
    }

    fn count_files(&self, path: &Path) -> u64 {
        match fs::symlink_metadata(path) {
            Ok(metadata) if metadata.is_dir() => count_folder_files(path),
            Ok(_) => 1,
            Err(_) => 0,
        }
    }

    fn moves_by_renaming(&self, from: &Path, to: &Path) -> bool {
        let Some(folder) = to.parent() else { return false };
        #[cfg(unix)]
        {
            use std::os::unix::fs::MetadataExt;
            match (fs::symlink_metadata(from), fs::metadata(folder)) {
                (Ok(from), Ok(folder)) => from.dev() == folder.dev(),
                _ => false,
            }
        }
        // The same drive, by its letter or share
        #[cfg(not(unix))]
        {
            from.components().next() == folder.components().next()
        }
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

    fn open_file(&self, path: &Path) -> Result<Box<dyn FileReader>, FileOpError> {
        Ok(Box::new(BufReader::new(File::open(path)?)))
    }

    fn create_file(&self, path: &Path) -> Result<Box<dyn FileWriter>, FileOpError> {
        Ok(Box::new(BufWriter::new(File::create_new(path)?)))
    }

    fn stat(&self, path: &Path) -> Result<ItemStat, FileOpError> {
        Ok(stat_from_metadata(&fs::symlink_metadata(path)?))
    }

    fn inspect_item(&self, path: &Path) -> Result<ItemDetails, FileOpError> {
        item_details(path)
    }
}

impl FileWriter for BufWriter<File> {
    fn finish(mut self: Box<Self>) -> Result<(), FileOpError> {
        Ok(self.flush()?)
    }
}

fn stat_from_metadata(metadata: &Metadata) -> ItemStat {
    let file_type = metadata.file_type();
    let kind = if file_type.is_symlink() {
        ItemKind::Link
    } else if file_type.is_dir() {
        ItemKind::Directory
    } else if file_type.is_file() {
        ItemKind::File
    } else {
        ItemKind::Other
    };
    ItemStat {
        kind,
        size: metadata.len(),
        modified: metadata.modified().ok().map(DateTime::from),
        mode: mode(metadata),
    }
}

#[cfg(unix)]
fn mode(metadata: &Metadata) -> Option<u32> {
    Some(std::os::unix::fs::MetadataExt::mode(metadata))
}

#[cfg(not(unix))]
fn mode(_: &Metadata) -> Option<u32> {
    None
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
        mode: mode(&metadata),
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
    let stat = metadata.as_ref().map(stat_from_metadata);
    let is_dir = stat.as_ref().is_some_and(|stat| stat.kind == ItemKind::Directory);
    QuickItem {
        path: entry.path(),
        item_type: if is_dir { ItemType::Directory } else { ItemType::File },
        size: stat.as_ref().map(|stat| stat.size).unwrap_or_default(),
        modified: stat.and_then(|stat| stat.modified),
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

/// The names or patterns of the folders a walk leaves out. An invalid
/// pattern is left out itself, so the others still work.
fn excluded_folders(patterns: &[String]) -> GlobSet {
    let mut set = GlobSetBuilder::new();
    for pattern in patterns {
        // Windows doesn't tell "Node_Modules" from "node_modules"
        match GlobBuilder::new(pattern).case_insensitive(cfg!(windows)).literal_separator(true).build() {
            Ok(glob) => { set.add(glob); }
            Err(e) => log::warn!("Ignoring the excluded folder {pattern:?}: {e}"),
        }
    }
    set.build().unwrap_or_else(|e| {
        log::warn!("Ignoring the excluded folders: {e}");
        GlobSet::empty()
    })
}

/// Whether the entry is a folder whose name is excluded; the walked folder never is.
fn is_excluded_folder(entry: &ignore::DirEntry, excluded: &GlobSet) -> bool {
    entry.depth() > 0
        && entry.file_type().is_some_and(|kind| kind.is_dir())
        && excluded.is_match(entry.file_name())
}

/// Hidden as in `item_from_entry`. Only Windows and macOS need the metadata,
/// which elsewhere would cost a system call for each item.
fn walked_entry_is_hidden(entry: &ignore::DirEntry) -> bool {
    #[cfg(any(windows, target_os = "macos"))]
    let metadata = entry.metadata().ok();
    #[cfg(not(any(windows, target_os = "macos")))]
    let metadata: Option<Metadata> = None;
    // The walked folder may be hidden itself
    entry.depth() > 0 && is_hidden(entry.file_name(), metadata.as_ref())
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

/// The files inside `folder`, read without the metadata of each: only their kind.
fn count_folder_files(folder: &Path) -> u64 {
    let Ok(entries) = fs::read_dir(folder) else { return 0 };
    entries.flatten()
        .map(|entry| match entry.file_type() {
            Ok(kind) if kind.is_dir() => count_folder_files(&entry.path()),
            _ => 1,
        })
        .sum()
}

/// Links are copied as links, without following them, where the system allows it.
fn copy_item(from: &Path, to: &Path, on_file_copied: &dyn Fn()) -> Result<(), FileOpError> {
    #[cfg(unix)]
    if fs::symlink_metadata(from)?.is_symlink() {
        std::os::unix::fs::symlink(fs::read_link(from)?, to)?;
        on_file_copied();
        return Ok(());
    }
    // Elsewhere creating links needs privileges the user may lack: the copy gets their content
    if fs::metadata(from)?.is_dir() {
        fs::create_dir(to)?;
        for entry in fs::read_dir(from)? {
            let entry = entry?;
            copy_item(&entry.path(), &to.join(entry.file_name()), on_file_copied)?;
        }
    } else {
        fs::copy(from, to)?;
        on_file_copied();
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use std::io::SeekFrom;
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

        assert_eq!(LocalFs.move_item(&a, &b, false, &|| {}), Err(FileOpError::AlreadyExists));
        assert_eq!(LocalFs.copy(&a, &b, false, &|| {}), Err(FileOpError::AlreadyExists));
        assert_eq!(LocalFs.create_item(&dir.0, Path::new("b"), false), Err(FileOpError::AlreadyExists));
        assert_eq!(fs::read_to_string(&b).unwrap(), "b");

        LocalFs.move_item(&a, &b, true, &|| {}).unwrap();
        assert!(!a.exists());
        assert_eq!(fs::read_to_string(&b).unwrap(), "a");
    }

    #[test]
    fn a_copy_reports_each_file_counted_before() {
        let dir = TestDir::new("count");
        let source = dir.0.join("source");
        fs::create_dir_all(source.join("inner/empty")).unwrap();
        fs::write(source.join("a"), "").unwrap();
        fs::write(source.join("inner/b"), "").unwrap();
        assert_eq!(LocalFs.count_files(&source), 2);
        assert_eq!(LocalFs.count_files(&source.join("a")), 1);
        assert_eq!(LocalFs.count_files(&dir.0.join("missing")), 0);

        let copied = std::cell::Cell::new(0);
        LocalFs.copy(&source, &dir.0.join("copy"), false, &|| copied.set(copied.get() + 1)).unwrap();
        assert_eq!(copied.get(), 2);
        assert!(LocalFs.moves_by_renaming(&source, &dir.0.join("moved")));
    }

    #[test]
    fn folders_are_copied_and_deleted_with_their_content() {
        let dir = TestDir::new("folders");
        let (source, copy) = (dir.0.join("source"), dir.0.join("copy"));
        fs::create_dir_all(source.join("inner")).unwrap();
        fs::write(source.join("inner/file"), "content").unwrap();

        LocalFs.copy(&source, &copy, false, &|| {}).unwrap();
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
        assert_eq!(LocalFs.copy(&source, &inside, false, &|| {}), Err(FileOpError::DestinationInsideSource));
        assert_eq!(LocalFs.move_item(&source, &inside, false, &|| {}), Err(FileOpError::DestinationInsideSource));
        assert_eq!(LocalFs.copy(&source, &source, true, &|| {}), Err(FileOpError::DestinationInsideSource));
        assert!(source.exists());
    }

    #[test]
    fn moving_onto_itself_changes_nothing() {
        let dir = TestDir::new("same");
        let file = dir.0.join("file");
        fs::write(&file, "content").unwrap();

        LocalFs.move_item(&file, &file, true, &|| {}).unwrap();
        assert_eq!(fs::read_to_string(&file).unwrap(), "content");
    }

    #[test]
    fn a_file_is_written_and_read_through_any_storage() {
        let storage: &dyn Storage = &LocalFs;
        let dir = TestDir::new("write");
        let path = dir.0.join("file");

        let mut writer = storage.create_file(&path).unwrap();
        writer.write_all(b"some content").unwrap();
        writer.finish().unwrap();

        let mut reader = storage.open_file(&path).unwrap();
        reader.seek(SeekFrom::Start(5)).unwrap();
        let mut rest = String::new();
        reader.read_to_string(&mut rest).unwrap();
        assert_eq!(rest, "content");
    }

    #[test]
    fn a_new_file_never_replaces_an_item() {
        let dir = TestDir::new("write-existing");
        let path = dir.0.join("file");
        fs::write(&path, "content").unwrap();

        assert_eq!(LocalFs.create_file(&path).err(), Some(FileOpError::AlreadyExists));
        assert_eq!(fs::read_to_string(&path).unwrap(), "content");
        assert_eq!(LocalFs.create_file(&dir.0.join("missing/file")).err(), Some(FileOpError::NotFound));
    }

    #[test]
    fn stat_tells_files_from_folders() {
        let dir = TestDir::new("stat");
        let file = dir.0.join("file");
        fs::write(&file, "content").unwrap();

        let stat = LocalFs.stat(&file).unwrap();
        assert_eq!((stat.kind, stat.size), (ItemKind::File, 7));
        assert!(stat.modified.is_some());
        assert_eq!(stat.mode, LocalFs.inspect_item(&file).unwrap().mode);
        assert_eq!(stat.mode.is_some(), cfg!(unix));
        assert_eq!(LocalFs.stat(&dir.0).unwrap().kind, ItemKind::Directory);
        assert_eq!(LocalFs.stat(&dir.0.join("missing")), Err(FileOpError::NotFound));
    }

    #[cfg(unix)]
    #[test]
    fn stat_describes_links_and_not_their_targets() {
        let dir = TestDir::new("stat-links");
        let (to_folder, broken, socket) = (dir.0.join("to-folder"), dir.0.join("broken"), dir.0.join("socket"));
        std::os::unix::fs::symlink(&dir.0, &to_folder).unwrap();
        std::os::unix::fs::symlink(dir.0.join("missing"), &broken).unwrap();
        let _listener = std::os::unix::net::UnixListener::bind(&socket).unwrap();

        assert_eq!(LocalFs.stat(&to_folder).unwrap().kind, ItemKind::Link);
        assert_eq!(LocalFs.stat(&broken).unwrap().kind, ItemKind::Link);
        assert_eq!(LocalFs.stat(&socket).unwrap().kind, ItemKind::Other);
    }

    /// Unlike symbolic links, junctions need no privileges.
    #[cfg(windows)]
    #[test]
    fn stat_describes_junctions_and_not_their_targets() {
        let dir = TestDir::new("stat-junction");
        let (target, junction) = (dir.0.join("target"), dir.0.join("junction"));
        fs::create_dir(&target).unwrap();
        let made = std::process::Command::new("cmd").args(["/C", "mklink", "/J"]).arg(&junction).arg(&target).output().unwrap();
        assert!(made.status.success());

        assert_eq!(LocalFs.stat(&junction).unwrap().kind, ItemKind::Link);
        assert_eq!(LocalFs.stat(&target).unwrap().kind, ItemKind::Directory);
    }

    #[cfg(unix)]
    #[test]
    fn links_are_copied_and_deleted_without_following_them() {
        let dir = TestDir::new("links");
        let (target, link, copy) = (dir.0.join("target"), dir.0.join("link"), dir.0.join("copy"));
        fs::create_dir(&target).unwrap();
        fs::write(target.join("file"), "content").unwrap();
        std::os::unix::fs::symlink(&target, &link).unwrap();

        LocalFs.copy(&link, &copy, false, &|| {}).unwrap();
        assert!(fs::symlink_metadata(&copy).unwrap().is_symlink());

        LocalFs.delete(&link).unwrap();
        assert!(target.join("file").exists());
    }

    /// The items found, sorted by path, and whether the walk stopped at the limit.
    fn walk(root: &Path, include_hidden: bool, respect_ignore_files: bool, max_items: usize) -> (Vec<WalkedItem>, bool) {
        let items = Mutex::new(Vec::new());
        let options = WalkOptions { include_hidden, respect_ignore_files, excluded_folders: Vec::new(), max_items };
        let truncated = LocalFs.walk(root, &options, &|batch| {
            items.lock().unwrap().extend(batch);
            true
        }).unwrap();
        let mut items = items.into_inner().unwrap();
        items.sort_by(|a, b| a.relative_path.cmp(&b.relative_path));
        (items, truncated)
    }

    fn walked_paths(walked: &(Vec<WalkedItem>, bool)) -> Vec<String> {
        walked.0.iter().map(|item| item.relative_path.to_string_lossy().replace('\\', "/")).collect()
    }

    #[test]
    fn walks_every_subfolder() {
        let dir = TestDir::new("walk");
        fs::create_dir_all(dir.0.join("b/inner")).unwrap();
        fs::write(dir.0.join("b/inner/deep.txt"), "").unwrap();
        fs::write(dir.0.join("a.txt"), "").unwrap();

        let walked = walk(&dir.0, false, false, 100);
        assert_eq!(walked_paths(&walked), ["a.txt", "b", "b/inner", "b/inner/deep.txt"]);
        assert!(walked.0[1].is_dir());
        assert!(!walked.0[3].is_dir());
        assert!(!walked.1);
    }

    #[cfg(unix)]
    #[test]
    fn hidden_items_are_walked_only_when_asked() {
        let dir = TestDir::new("walk-hidden");
        fs::create_dir_all(dir.0.join(".hidden")).unwrap();
        fs::write(dir.0.join(".hidden/inside.txt"), "").unwrap();
        fs::write(dir.0.join("shown.txt"), "").unwrap();

        assert_eq!(walked_paths(&walk(&dir.0, false, false, 100)), ["shown.txt"]);
        assert_eq!(walked_paths(&walk(&dir.0, true, false, 100)), [".hidden", ".hidden/inside.txt", "shown.txt"]);
    }

    #[test]
    fn ignore_files_are_respected_only_when_asked() {
        let dir = TestDir::new("walk-ignore");
        fs::create_dir_all(dir.0.join("target")).unwrap();
        fs::write(dir.0.join("target/build.o"), "").unwrap();
        fs::write(dir.0.join(".ignore"), "target/\n").unwrap();

        assert_eq!(walked_paths(&walk(&dir.0, true, true, 100)), [".ignore"]);
        assert_eq!(walked_paths(&walk(&dir.0, true, false, 100)), [".ignore", "target", "target/build.o"]);
    }

    #[test]
    fn excluded_folders_are_left_out_with_their_content() {
        let dir = TestDir::new("walk-excluded");
        fs::create_dir_all(dir.0.join("app/node_modules/lib")).unwrap();
        fs::create_dir_all(dir.0.join("pkg.egg-info")).unwrap();
        fs::write(dir.0.join("app/node_modules/lib/index.js"), "").unwrap();
        // Only folders are excluded
        fs::write(dir.0.join("app/venv"), "").unwrap();

        let options = WalkOptions {
            include_hidden: true,
            respect_ignore_files: false,
            excluded_folders: vec!["node_modules".into(), "venv".into(), "*.egg-info".into(), "[invalid".into()],
            max_items: 100,
        };
        let items = Mutex::new(Vec::new());
        LocalFs.walk(&dir.0, &options, &|batch| {
            items.lock().unwrap().extend(batch);
            true
        }).unwrap();
        let mut paths: Vec<_> = items.into_inner().unwrap().iter().map(|item| item.relative_path.to_string_lossy().replace('\\', "/")).collect();
        paths.sort();
        assert_eq!(paths, ["app", "app/venv"]);

        // The walked folder itself is never excluded
        let inside = dir.0.join("app/node_modules");
        let found = AtomicUsize::new(0);
        LocalFs.walk(&inside, &options, &|batch| {
            found.fetch_add(batch.len(), Ordering::SeqCst);
            true
        }).unwrap();
        assert_eq!(found.into_inner(), 2);
    }

    #[test]
    fn the_walk_stops_when_asked() {
        let dir = TestDir::new("walk-stop");
        for i in 0..WALK_BATCH_SIZE * 3 {
            fs::write(dir.0.join(format!("{i}.txt")), "").unwrap();
        }
        let batches = AtomicUsize::new(0);
        let options = WalkOptions { include_hidden: false, respect_ignore_files: false, excluded_folders: Vec::new(), max_items: usize::MAX };
        LocalFs.walk(&dir.0, &options, &|_| {
            batches.fetch_add(1, Ordering::SeqCst);
            false
        }).unwrap();
        // Other threads may hand over a batch before they see the stop
        assert!(batches.into_inner() < 3);
    }

    #[test]
    fn the_walk_stops_at_the_limit() {
        let dir = TestDir::new("walk-limit");
        for i in 0..10 {
            fs::write(dir.0.join(format!("{i}.txt")), "").unwrap();
        }
        let (items, truncated) = walk(&dir.0, false, false, 4);
        assert_eq!(items.len(), 4);
        assert!(truncated);
    }

    #[test]
    fn walking_a_missing_folder_is_an_error() {
        let dir = TestDir::new("walk-missing");
        let options = WalkOptions { include_hidden: false, respect_ignore_files: true, excluded_folders: Vec::new(), max_items: 10 };
        let result = LocalFs.walk(&dir.0.join("missing"), &options, &|_| true);
        assert!(matches!(result, Err(LoadDirError::NotFound)));
    }

    #[test]
    fn missing_items_are_reported() {
        let dir = TestDir::new("missing");
        let missing = dir.0.join("missing");
        assert_eq!(LocalFs.delete(&missing), Err(FileOpError::NotFound));
        assert_eq!(LocalFs.trash(&missing), Err(FileOpError::NotFound));
        assert_eq!(LocalFs.move_item(&missing, &dir.0.join("to"), false, &|| {}), Err(FileOpError::NotFound));
    }
}
