use std::{env::home_dir, path::{Path, PathBuf}, sync::OnceLock};
use directories::ProjectDirs;

/// Set in clean mode (`--clean`): the empty temporary folder that takes the place
/// of all the user's folders, so that no setting of theirs is read or changed.
static CLEAN_ROOT: OnceLock<PathBuf> = OnceLock::new();

/// A new folder for clean mode, inside the system's temporary folder and
/// named after this process, so that two clean windows never share it.
/// It is not created: nothing needs it until something is saved.
pub fn new_clean_root() -> PathBuf {
    std::env::temp_dir().join(format!("quickfiles-clean-{}", std::process::id()))
}

/// Starts clean mode: from now on every user folder is inside `root`.
/// Only the first call has effect, and it must come before any of them is read.
pub fn use_clean_root(root: PathBuf) {
    let _ = CLEAN_ROOT.set(root);
}

/// The folder of clean mode, `None` outside of it.
pub fn clean_root() -> Option<&'static Path> {
    CLEAN_ROOT.get().map(PathBuf::as_path)
}

/// Removes the folder of clean mode, if any, with all it holds. Both the UI and
/// its daemon call it when they stop: whichever comes last finds it still there.
pub fn remove_clean_root() {
    let Some(root) = clean_root() else { return };
    match std::fs::remove_dir_all(root) {
        Err(e) if e.kind() != std::io::ErrorKind::NotFound => {
            log::warn!("Could not remove the folder of clean mode {}: {e}", root.display());
        }
        _ => {}
    }
}

/// Folder of the user's configuration files (config, keymap), as typical
/// for the operating system. `None` when the system doesn't provide one.
pub fn config_dir() -> Option<PathBuf> {
    if let Some(root) = clean_root() {
        return Some(root.join("config"));
    }
    ProjectDirs::from("it", "andreadev", "quickfiles").map(|dirs| dirs.config_dir().to_path_buf())
}

/// Folder of the color themes, one JSON file each, inside the configuration folder.
pub fn themes_dir() -> Option<PathBuf> {
    config_dir().map(|dir| dir.join("themes"))
}

/// Folder of the user's icons, inside the configuration folder: they take
/// the place of the application's icons with the same name.
pub fn icons_dir() -> Option<PathBuf> {
    config_dir().map(|dir| dir.join("icons"))
}

/// Folder of the data the application keeps over time (markers), as typical
/// for the operating system: on Linux `~/.local/share/quickfiles`.
/// `None` when the system doesn't provide one.
pub fn data_dir() -> Option<PathBuf> {
    if let Some(root) = clean_root() {
        return Some(root.join("data"));
    }
    ProjectDirs::from("it", "andreadev", "quickfiles").map(|dirs| dirs.data_dir().to_path_buf())
}

/// Folder of what the application leaves behind but doesn't need (logs):
/// on Linux `~/.local/state/quickfiles`, elsewhere the local data folder.
/// `None` when the system doesn't provide one.
pub fn state_dir() -> Option<PathBuf> {
    if let Some(root) = clean_root() {
        return Some(root.join("state"));
    }
    ProjectDirs::from("it", "andreadev", "quickfiles")
        .map(|dirs| dirs.state_dir().unwrap_or(dirs.data_local_dir()).to_path_buf())
}

/// Replaces a leading "~" with the home folder.
pub fn expand_home(path: &str) -> PathBuf {
    let home = home_dir();
    match (path.strip_prefix('~'), home) {
        (Some(rest), Some(home)) => home.join(rest.trim_start_matches(['/', '\\'])),
        _ => PathBuf::from(path),
    }
}

/// Serializes a path as its native bytes, for `#[serde(with = "...")]`: unlike
/// the default, which accepts only UTF-8, it keeps every file name. The bytes
/// are those of the platform, fine since UI and daemon share the machine.
pub mod native {
    use std::path::{Path, PathBuf};
    use serde::{Deserialize, Deserializer, Serialize, Serializer};

    #[cfg(unix)]
    pub fn serialize<S: Serializer>(path: &Path, serializer: S) -> Result<S::Ok, S::Error> {
        use std::os::unix::ffi::OsStrExt;
        path.as_os_str().as_bytes().serialize(serializer)
    }

    #[cfg(unix)]
    pub fn deserialize<'de, D: Deserializer<'de>>(deserializer: D) -> Result<PathBuf, D::Error> {
        use std::os::unix::ffi::OsStringExt;
        let bytes = Vec::<u8>::deserialize(deserializer)?;
        Ok(PathBuf::from(std::ffi::OsString::from_vec(bytes)))
    }

    // Windows paths are UTF-16, possibly with unpaired surrogates
    #[cfg(windows)]
    pub fn serialize<S: Serializer>(path: &Path, serializer: S) -> Result<S::Ok, S::Error> {
        use std::os::windows::ffi::OsStrExt;
        path.as_os_str().encode_wide().collect::<Vec<u16>>().serialize(serializer)
    }

    #[cfg(windows)]
    pub fn deserialize<'de, D: Deserializer<'de>>(deserializer: D) -> Result<PathBuf, D::Error> {
        use std::os::windows::ffi::OsStringExt;
        let units = Vec::<u16>::deserialize(deserializer)?;
        Ok(PathBuf::from(std::ffi::OsString::from_wide(&units)))
    }
}

/// Like `native`, for a path that may be missing.
pub mod native_option {
    use std::path::{Path, PathBuf};
    use serde::{Deserialize, Deserializer, Serialize, Serializer};

    #[derive(Serialize)]
    struct Borrowed<'a>(#[serde(with = "super::native")] &'a Path);

    #[derive(Deserialize)]
    struct Owned(#[serde(with = "super::native")] PathBuf);

    pub fn serialize<S: Serializer>(path: &Option<PathBuf>, serializer: S) -> Result<S::Ok, S::Error> {
        path.as_deref().map(Borrowed).serialize(serializer)
    }

    pub fn deserialize<'de, D: Deserializer<'de>>(deserializer: D) -> Result<Option<PathBuf>, D::Error> {
        Ok(Option::<Owned>::deserialize(deserializer)?.map(|owned| owned.0))
    }
}
