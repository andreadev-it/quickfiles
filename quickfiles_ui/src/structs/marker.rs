use std::fs;
use std::io::ErrorKind;
use std::path::PathBuf;
use directories::UserDirs;
use gpui::{App, Context};
use quickfiles_core::paths::data_dir;
use crate::components::icon_exists;
use crate::features::toasts::ToastExtension;
use crate::structs::Toast;

const MARKERS_FILE: &str = "markers";
pub const DEFAULT_MARKER_ICON: &str = "folder";

/// A remembered folder, under a letter.
#[derive(Clone, Debug, PartialEq)]
pub struct Marker {
    pub letter: char,
    /// Name of an icon of `assets/icons`; an unknown one is kept, and shown as the default
    pub icon: String,
    pub path: PathBuf,
}

impl Marker {
    /// The folder's name; a path without a last component ("/") is shown whole.
    pub fn name(&self) -> String {
        self.path.file_name().unwrap_or(self.path.as_os_str()).to_string_lossy().into_owned()
    }

    /// `icon`, or the default icon if no icon has that name.
    pub fn icon_name(&self) -> &str {
        if icon_exists(&self.icon) { &self.icon } else { DEFAULT_MARKER_ICON }
    }
}

/// Markers: remembered folders by letter (a-z, A-Z), in the user's order: the order of the file, with new
/// markers at the end. They are saved in the data folder, one per line:
/// the letter, the icon and the path, separated by a space ("d download /home/me/Downloads").
#[derive(Debug, Default)]
pub struct Markers {
    markers: Vec<Marker>,
}

impl Markers {
    /// Loads the markers file. When it doesn't exist, it is created with
    /// the default markers (home, downloads and the other user folders).
    pub fn load(cx: &mut App) -> Self {
        let Some(path) = file_path() else {
            return Self::default();
        };
        match fs::read_to_string(&path) {
            Ok(source) => {
                let (markers, invalid_lines) = parse(&source);
                if !invalid_lines.is_empty() {
                    let message = format!("Ignored {} invalid lines of the markers", invalid_lines.len());
                    cx.toast(Toast::warning(message).details(invalid_lines.join("\n")).persistent());
                }
                Self { markers }
            }
            Err(e) if e.kind() == ErrorKind::NotFound => {
                let markers = Self { markers: default_markers() };
                markers.save(cx);
                markers
            }
            Err(e) => {
                log::warn!("Could not read the markers {}: {e}", path.display());
                cx.toast(Toast::warning("Could not read the markers").details(e.to_string()).persistent());
                Self::default()
            }
        }
    }

    pub fn get(&self, letter: char) -> Option<&PathBuf> {
        self.markers.iter().find(|marker| marker.letter == letter).map(|marker| &marker.path)
    }

    /// Sets the marker of `letter`, keeping its place and its icon if it already exists.
    /// Characters other than letters are ignored.
    pub fn set(&mut self, letter: char, path: PathBuf, cx: &mut Context<Self>) {
        if !is_marker_letter(letter) {
            return;
        }
        match self.markers.iter_mut().find(|marker| marker.letter == letter) {
            Some(marker) => marker.path = path,
            None => self.markers.push(Marker { letter, icon: DEFAULT_MARKER_ICON.into(), path }),
        }
        self.save(cx);
        cx.notify();
    }

    pub fn delete(&mut self, letter: char, cx: &mut Context<Self>) {
        let len = self.markers.len();
        self.markers.retain(|marker| marker.letter != letter);
        if self.markers.len() != len {
            self.save(cx);
            cx.notify();
        }
    }

    pub fn iter(&self) -> impl Iterator<Item = &Marker> {
        self.markers.iter()
    }

    /// Writes all the markers to the file, creating its folder if needed.
    fn save(&self, cx: &mut App) {
        let Some(path) = file_path() else { return };
        if let Some(dir) = path.parent()
            && let Err(e) = fs::create_dir_all(dir)
        {
            log::error!("Could not create the folder {}: {e}", dir.display());
            cx.toast(Toast::error("Could not save the markers").details(e.to_string()));
            return;
        }
        if let Err(e) = fs::write(&path, to_text(&self.markers)) {
            log::error!("Could not save the markers {}: {e}", path.display());
            cx.toast(Toast::error("Could not save the markers").details(e.to_string()));
        }
    }
}

/// Markers use the letters; digits are for the devices.
pub fn is_marker_letter(c: char) -> bool {
    c.is_ascii_alphabetic()
}

fn file_path() -> Option<PathBuf> {
    data_dir().map(|dir| dir.join(MARKERS_FILE))
}

/// Reads one marker per line, in order, along with the invalid lines, which
/// are skipped. Empty lines are ignored, and a letter used twice keeps its
/// first place and its last icon and path.
fn parse(source: &str) -> (Vec<Marker>, Vec<&str>) {
    let mut markers: Vec<Marker> = Vec::new();
    let mut invalid_lines = Vec::new();
    for line in source.lines().filter(|line| !line.trim().is_empty()) {
        let Some(marker) = parse_line(line) else {
            log::warn!("Ignoring the invalid marker line \"{line}\"");
            invalid_lines.push(line);
            continue;
        };
        match markers.iter_mut().find(|m| m.letter == marker.letter) {
            Some(existing) => *existing = marker,
            None => markers.push(marker),
        }
    }
    (markers, invalid_lines)
}

/// "d download /home/me/Downloads". The older lines without the icon
/// ("d /home/me/Downloads") take the default one: a path has a separator, an icon never.
fn parse_line(line: &str) -> Option<Marker> {
    let mut chars = line.chars();
    let letter = chars.next().filter(|letter| is_marker_letter(*letter))?;
    let rest = chars.as_str().strip_prefix(' ').filter(|rest| !rest.is_empty())?;
    let (icon, path) = match rest.split_once(' ') {
        Some((icon, path)) if !icon.contains(std::path::is_separator) && !path.is_empty() => (icon, path),
        _ => (DEFAULT_MARKER_ICON, rest),
    };
    Some(Marker { letter, icon: icon.into(), path: PathBuf::from(path) })
}

fn to_text(markers: &[Marker]) -> String {
    markers
        .iter()
        .map(|marker| format!("{} {} {}\n", marker.letter, marker.icon, marker.path.display()))
        .collect()
}

/// The user folders that exist, each under a letter recalling its name.
fn default_markers() -> Vec<Marker> {
    let Some(dirs) = UserDirs::new() else {
        return Vec::new();
    };
    [
        ('h', "house", Some(dirs.home_dir())),
        ('d', "download", dirs.download_dir()),
        ('o', "folder", dirs.document_dir()),
        ('k', "desktop", dirs.desktop_dir()),
        ('p', "images", dirs.picture_dir()),
        ('m', "music", dirs.audio_dir()),
        ('v', "video", dirs.video_dir()),
    ]
    .into_iter()
    .filter_map(|(letter, icon, dir)| {
        let dir = dir.filter(|dir| dir.is_dir())?;
        Some(Marker { letter, icon: icon.into(), path: dir.to_path_buf() })
    })
    .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn marker(letter: char, icon: &str, path: &str) -> Marker {
        Marker { letter, icon: icon.into(), path: PathBuf::from(path) }
    }

    #[test]
    fn parses_letters_icons_and_paths_with_spaces() {
        let (markers, _) = parse("b folder /home/me/My Documents\n\na images /tmp\n");
        assert_eq!(markers, [
            marker('b', "folder", "/home/me/My Documents"),
            marker('a', "images", "/tmp"),
        ]);
    }

    #[test]
    fn lines_without_icon_take_the_default() {
        let (markers, _) = parse("b /home/me/My Documents\n");
        assert_eq!(markers, [marker('b', DEFAULT_MARKER_ICON, "/home/me/My Documents")]);
    }

    #[test]
    fn skips_invalid_lines_and_keeps_the_last_duplicate_in_the_first_place() {
        let (markers, invalid_lines) = parse("ab /no-space-after-letter\nc\n /no-letter\n1 /digit\nd folder /first\ne folder /other\nd video /second\n");
        assert_eq!(markers, [
            marker('d', "video", "/second"),
            marker('e', "folder", "/other"),
        ]);
        assert_eq!(invalid_lines, ["ab /no-space-after-letter", "c", " /no-letter", "1 /digit"]);
    }

    #[test]
    fn text_is_read_back_unchanged() {
        let text = "b bookmark /home/me\na folder /home/me/My Documents\n";
        assert_eq!(to_text(&parse(text).0), text);
    }
}
