use std::borrow::Cow;
use std::collections::HashMap;
use std::fs;
use std::io::{self, ErrorKind};
use std::path::Path;
use std::sync::{LazyLock, RwLock};
use anyhow::{anyhow, Result};
use gpui::AssetSource;
use rust_embed::RustEmbed;

#[derive(RustEmbed, Debug)]
#[folder = "../assets"]
#[include = "icons/**/*"]
#[include = "keymaps/**/*"]
pub struct Assets;

const ICONS_PREFIX: &str = "icons/";
const ICON_EXTENSION: &str = "svg";

/// The icons of the user's icons folder, by name, read by `load_user_icons`.
/// Kept in memory: GPUI asks for an icon from any thread, and the icons are
/// asked whether they exist at each render.
static USER_ICONS: LazyLock<RwLock<HashMap<String, Vec<u8>>>> = LazyLock::new(Default::default);

impl AssetSource for Assets {
    /// The user's icons first, then the embedded files.
    fn load(&self, path: &str) -> Result<Option<Cow<'static, [u8]>>> {
        log::debug!("Loading asset {}", path);
        if let Some(bytes) = user_icon_name(path).and_then(user_icon) {
            return Ok(Some(Cow::Owned(bytes)));
        }
        Self::get(path)
            .map(|f| Some(f.data))
            .ok_or_else(|| anyhow!("Could not find asset at path {}", path))
    }

    fn list(&self, path: &str) -> Result<Vec<gpui::SharedString>> {
        Ok(Self::iter()
            .filter_map(|p| {
                if p.starts_with(path) {
                    Some(p.into())
                } else {
                    None
                }
            })
            .collect())
    }
}

/// "folder" for "icons/folder.svg".
fn user_icon_name(path: &str) -> Option<&str> {
    path.strip_prefix(ICONS_PREFIX)?.strip_suffix(".svg")
}

fn user_icon(name: &str) -> Option<Vec<u8>> {
    USER_ICONS.read().ok()?.get(name).cloned()
}

/// Whether the user has an icon with that name.
pub fn is_user_icon(name: &str) -> bool {
    USER_ICONS.read().is_ok_and(|icons| icons.contains_key(name))
}

/// The names of the user's icons.
pub fn user_icon_names() -> Vec<String> {
    USER_ICONS.read().map(|icons| icons.keys().cloned().collect()).unwrap_or_default()
}

/// The problems found reading the user's icons.
#[derive(Debug, Default)]
pub struct UserIconsProblems {
    /// The folder exists but could not be read: no user icon is used
    pub folder_error: Option<io::Error>,
    /// The files skipped, each with what is wrong with it
    pub invalid_files: Vec<String>,
}

/// Reads the `.svg` files of `dir`, replacing the user's icons read before.
/// A missing folder has no icons; the files that can't be read or aren't
/// valid SVG are skipped, and returned with the folder's error, if any.
pub fn load_user_icons(dir: Option<&Path>) -> UserIconsProblems {
    let mut problems = UserIconsProblems::default();
    let icons = match dir.map(read_icons) {
        None => HashMap::new(),
        Some(Ok((icons, invalid_files))) => {
            problems.invalid_files = invalid_files;
            icons
        }
        Some(Err(e)) if e.kind() == ErrorKind::NotFound => HashMap::new(),
        Some(Err(e)) => {
            problems.folder_error = Some(e);
            HashMap::new()
        }
    };
    if let Ok(mut user_icons) = USER_ICONS.write() {
        *user_icons = icons;
    }
    problems
}

type Icons = HashMap<String, Vec<u8>>;

fn read_icons(dir: &Path) -> io::Result<(Icons, Vec<String>)> {
    let mut icons = HashMap::new();
    let mut invalid_files = Vec::new();
    for entry in fs::read_dir(dir)? {
        let path = entry?.path();
        if !path.is_file() || path.extension().is_none_or(|extension| extension != ICON_EXTENSION) {
            continue;
        }
        let Some(name) = path.file_stem().and_then(|stem| stem.to_str()) else { continue };
        // The markers file separates the icon from the path with a space
        if name.contains(char::is_whitespace) {
            log::warn!("Ignoring the icon {}: its name has spaces", path.display());
            invalid_files.push(format!("{}: the name has spaces", path.display()));
            continue;
        }
        match fs::read(&path).map_err(|e| e.to_string()).and_then(|bytes| check_svg(&bytes).map(|()| bytes)) {
            Ok(bytes) => {
                icons.insert(name.to_string(), bytes);
            }
            Err(e) => {
                log::warn!("Ignoring the icon {}: {e}", path.display());
                invalid_files.push(format!("{}: {e}", path.display()));
            }
        }
    }
    invalid_files.sort();
    Ok((icons, invalid_files))
}

fn check_svg(bytes: &[u8]) -> Result<(), String> {
    usvg::Tree::from_data(bytes, &usvg::Options::default()).map(|_| ()).map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    const SVG: &str = r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 16 16"><rect width="16" height="16"/></svg>"#;

    #[test]
    fn reads_the_valid_svg_files_and_lists_the_invalid_ones() {
        let dir = std::env::temp_dir().join(format!("quickfiles-icons-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(dir.join("folder.svg.d")).unwrap();
        fs::write(dir.join("folder.svg"), SVG).unwrap();
        fs::write(dir.join("broken.svg"), "not an svg").unwrap();
        fs::write(dir.join("two words.svg"), SVG).unwrap();
        fs::write(dir.join("notes.txt"), "ignored").unwrap();

        let (icons, invalid_files) = read_icons(&dir).unwrap();
        fs::remove_dir_all(&dir).unwrap();

        assert_eq!(icons.keys().collect::<Vec<_>>(), ["folder"]);
        assert_eq!(invalid_files.len(), 2);
        assert!(invalid_files[0].contains("broken.svg"));
        assert!(invalid_files[1].contains("two words.svg"));
    }

    #[test]
    fn finds_the_name_of_an_icon_path() {
        assert_eq!(user_icon_name("icons/folder.svg"), Some("folder"));
        assert_eq!(user_icon_name("keymaps/default.json"), None);
    }
}
