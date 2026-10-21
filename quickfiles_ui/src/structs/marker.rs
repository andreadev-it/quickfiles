use std::fs;
use std::io::ErrorKind;
use std::path::PathBuf;
use directories::UserDirs;
use gpui::Context;
use quickfiles_core::paths::data_dir;

const MARKERS_FILE: &str = "markers";

/// Markers: remembered folders by letter (a-z, A-Z), in the user's order: the order of the file, with new
/// markers at the end. They are saved in the data folder, one per line:
/// the letter, a space and the path ("d /home/me/Downloads").
#[derive(Debug, Default)]
pub struct Markers {
    markers: Vec<(char, PathBuf)>,
}

impl Markers {
    /// Loads the markers file. When it doesn't exist, it is created with
    /// the default markers (home, downloads and the other user folders).
    pub fn load() -> Self {
        let Some(path) = file_path() else {
            return Self::default();
        };
        match fs::read_to_string(&path) {
            Ok(source) => Self { markers: parse(&source) },
            Err(e) if e.kind() == ErrorKind::NotFound => {
                let markers = Self { markers: default_markers() };
                markers.save();
                markers
            }
            Err(e) => {
                eprintln!("Could not read the markers {}: {e}", path.display());
                Self::default()
            }
        }
    }

    pub fn get(&self, letter: char) -> Option<&PathBuf> {
        self.markers.iter().find(|(l, _)| *l == letter).map(|(_, path)| path)
    }

    /// Sets the marker of `letter`, keeping its place if it already exists.
    /// Characters other than letters are ignored.
    pub fn set(&mut self, letter: char, path: PathBuf, cx: &mut Context<Self>) {
        if !is_marker_letter(letter) {
            return;
        }
        insert_or_replace(&mut self.markers, letter, path);
        self.save();
        cx.notify();
    }

    pub fn delete(&mut self, letter: char, cx: &mut Context<Self>) {
        let len = self.markers.len();
        self.markers.retain(|(l, _)| *l != letter);
        if self.markers.len() != len {
            self.save();
            cx.notify();
        }
    }

    pub fn iter(&self) -> impl Iterator<Item = (char, &PathBuf)> {
        self.markers.iter().map(|(letter, path)| (*letter, path))
    }

    /// Writes all the markers to the file, creating its folder if needed.
    fn save(&self) {
        let Some(path) = file_path() else { return };
        if let Some(dir) = path.parent()
            && let Err(e) = fs::create_dir_all(dir)
        {
            eprintln!("Could not create the folder {}: {e}", dir.display());
            return;
        }
        if let Err(e) = fs::write(&path, to_text(&self.markers)) {
            eprintln!("Could not save the markers {}: {e}", path.display());
        }
    }
}

/// Replaces the marker of `letter` in its place, or adds it at the end.
fn insert_or_replace(markers: &mut Vec<(char, PathBuf)>, letter: char, path: PathBuf) {
    match markers.iter_mut().find(|(l, _)| *l == letter) {
        Some(entry) => entry.1 = path,
        None => markers.push((letter, path)),
    }
}

/// Markers use the letters; digits are for the devices.
pub fn is_marker_letter(c: char) -> bool {
    c.is_ascii_alphabetic()
}

fn file_path() -> Option<PathBuf> {
    data_dir().map(|dir| dir.join(MARKERS_FILE))
}

/// Reads one marker per line, in order. Empty lines are ignored, invalid ones
/// are reported and skipped, and a letter used twice keeps its first place
/// and its last path.
fn parse(source: &str) -> Vec<(char, PathBuf)> {
    let mut markers = Vec::new();
    for line in source.lines().filter(|line| !line.trim().is_empty()) {
        let mut chars = line.chars();
        let letter = chars.next().filter(|letter| is_marker_letter(*letter));
        let path = chars.as_str().strip_prefix(' ').filter(|path| !path.is_empty());
        match letter.zip(path) {
            Some((letter, path)) => {
                insert_or_replace(&mut markers, letter, PathBuf::from(path));
            }
            None => eprintln!("Ignoring the invalid marker line \"{line}\""),
        }
    }
    markers
}

fn to_text(markers: &[(char, PathBuf)]) -> String {
    markers
        .iter()
        .map(|(letter, path)| format!("{letter} {}\n", path.display()))
        .collect()
}

/// The user folders that exist, each under a letter recalling its name.
fn default_markers() -> Vec<(char, PathBuf)> {
    let Some(dirs) = UserDirs::new() else {
        return Vec::new();
    };
    [
        ('h', Some(dirs.home_dir())),
        ('d', dirs.download_dir()),
        ('o', dirs.document_dir()),
        ('k', dirs.desktop_dir()),
        ('p', dirs.picture_dir()),
        ('m', dirs.audio_dir()),
        ('v', dirs.video_dir()),
    ]
    .into_iter()
    .filter_map(|(letter, dir)| dir.filter(|dir| dir.is_dir()).map(|dir| (letter, dir)))
    .map(|(letter, dir)| (letter, dir.to_path_buf()))
    .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_letters_and_paths_with_spaces() {
        let markers = parse("b /home/me/My Documents\n\na /tmp\n");
        assert_eq!(markers, [
            ('b', PathBuf::from("/home/me/My Documents")),
            ('a', PathBuf::from("/tmp")),
        ]);
    }

    #[test]
    fn skips_invalid_lines_and_keeps_the_last_duplicate_in_the_first_place() {
        let markers = parse("ab /no-space-after-letter\nc\n /no-letter\n1 /digit\nd /first\ne /other\nd /second\n");
        assert_eq!(markers, [
            ('d', PathBuf::from("/second")),
            ('e', PathBuf::from("/other")),
        ]);
    }

    #[test]
    fn text_is_read_back_unchanged() {
        let text = "b /home/me\na /home/me/My Documents\n";
        assert_eq!(to_text(&parse(text)), text);
    }
}
