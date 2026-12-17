//! Where the desktops keep their files, and what the environment says about
//! the user, as the XDG base directory specification and the locales define it.

use std::env;
use std::ffi::OsStr;
use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};

pub fn home_folder() -> Option<PathBuf> {
    env::var_os("HOME").map(PathBuf::from).filter(|path| path.is_absolute())
}

/// The folders of the applications, the icons and the MIME types: the user's
/// one first, as it has the last word.
pub fn data_dirs() -> Vec<PathBuf> {
    base_dirs("XDG_DATA_HOME", ".local/share", "XDG_DATA_DIRS", "/usr/local/share:/usr/share")
}

/// The folders of the settings, the user's one first.
pub fn config_dirs() -> Vec<PathBuf> {
    base_dirs("XDG_CONFIG_HOME", ".config", "XDG_CONFIG_DIRS", "/etc/xdg")
}

fn base_dirs(user_variable: &str, in_home: &str, system_variable: &str, system_default: &str) -> Vec<PathBuf> {
    let user = env::var_os(user_variable)
        .map(PathBuf::from)
        .filter(|path| path.is_absolute())
        .or_else(|| home_folder().map(|home| home.join(in_home)));
    let system = env::var_os(system_variable).filter(|dirs| !dirs.is_empty()).unwrap_or_else(|| system_default.into());
    // The specification says to ignore the relative paths
    user.into_iter().chain(env::split_paths(&system).filter(|path| path.is_absolute())).collect()
}

/// The names of the running desktop, like "ubuntu" and "gnome", in lowercase.
pub fn desktops() -> Vec<String> {
    let desktops = env::var("XDG_CURRENT_DESKTOP").unwrap_or_default();
    desktops.split(':').filter(|name| !name.is_empty()).map(str::to_lowercase).collect()
}

/// The user's locale, like "it_IT.UTF-8".
pub fn locale() -> String {
    ["LC_ALL", "LC_MESSAGES", "LANG"].iter()
        .filter_map(|name| env::var(name).ok())
        .find(|locale| !locale.is_empty())
        .unwrap_or_default()
}

/// Whether `program`, a path or the name of one in `PATH`, can be run.
pub fn has_program(program: &str) -> bool {
    if program.contains('/') {
        return is_executable(Path::new(program));
    }
    let path = env::var_os("PATH");
    env::split_paths(path.as_deref().unwrap_or(OsStr::new(""))).any(|dir| is_executable(&dir.join(program)))
}

fn is_executable(path: &Path) -> bool {
    fs::metadata(path).is_ok_and(|metadata| metadata.is_file() && metadata.permissions().mode() & 0o111 != 0)
}
