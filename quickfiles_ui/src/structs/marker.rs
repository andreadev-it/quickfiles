use std::fs;
use std::io::{self, ErrorKind};
use std::path::{Path, PathBuf};
use directories::UserDirs;
use gpui::{App, Context};
use quickfiles_core::paths::data_dir;
use quickfiles_core::protocol::AppEvent;
use crate::components::icon_exists;
use crate::daemon;
use crate::features::toasts::ToastExtension;
use crate::structs::Toast;

const MARKERS_FILE: &str = "markers";
pub const DEFAULT_MARKER_ICON: &str = "folder";
/// Written in the file in place of the letter of a marker without one.
const NO_LETTER: char = '-';

/// Tells a marker apart while the app runs, whatever its letter and place:
/// it is not saved, and a marker read again keeps it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct MarkerId(u64);

impl MarkerId {
    /// For the ids of the marker's elements.
    pub fn as_u64(self) -> u64 {
        self.0
    }
}

/// A remembered folder, under a letter or not.
#[derive(Clone, Debug, PartialEq)]
pub struct Marker {
    /// Given by `Markers`; the default one until then
    pub id: MarkerId,
    pub letter: Option<char>,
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

/// What adding a marker did.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MarkerAdded {
    New(MarkerId),
    /// The letter's marker now has the folder, or the folder's marker now has the letter
    Updated(MarkerId),
    /// No letter was given and the folder already has this marker: nothing changed
    AlreadyMarked(MarkerId),
}

/// Markers: remembered folders, in the user's order: the order of the file, with new
/// markers at the end. A marker may have a letter (a-z, A-Z), used by one
/// marker at most. They are saved in the data folder, one per line:
/// the letter ("-" without one), the icon and the path, separated by a space
/// ("d download /home/me/Downloads").
///
/// Each change is saved and announced to the other windows, through the
/// daemon: they read the file again.
#[derive(Debug, Default)]
pub struct Markers {
    list: MarkerList,
}

impl Markers {
    /// Loads the markers file. When it doesn't exist, it is created with
    /// the default markers (home, downloads and the other user folders).
    pub fn load(cx: &mut App) -> Self {
        let mut markers = Self::default();
        match read_file(cx) {
            Ok(Some(saved)) => {
                markers.list.adopt(saved);
            }
            Ok(None) => {
                markers.list.adopt(default_markers());
                markers.save(cx);
            }
            Err(()) => {}
        }
        markers
    }

    /// Reads the file again, after another window changed it. The markers
    /// with the same letter and folder as before keep their id.
    pub fn reload(&mut self, cx: &mut Context<Self>) {
        // A missing file has no markers: nobody deletes it but the user
        let saved = match read_file(cx) {
            Ok(saved) => saved.unwrap_or_default(),
            Err(()) => return,
        };
        if self.list.adopt(saved) {
            cx.notify();
        }
    }

    /// The folder of the marker with `letter`.
    pub fn get(&self, letter: char) -> Option<&PathBuf> {
        self.by_letter(letter).map(|marker| &marker.path)
    }

    pub fn by_letter(&self, letter: char) -> Option<&Marker> {
        self.list.markers.iter().find(|marker| marker.letter == Some(letter))
    }

    pub fn iter(&self) -> impl Iterator<Item = &Marker> {
        self.list.markers.iter()
    }

    /// Marks `path`, with a letter or not. With a letter, its marker gets the
    /// folder, keeping its place and icon; if it has none, a marker of the
    /// folder without a letter gets the letter. Without a letter, a folder
    /// already marked is left as it is. Characters other than letters are ignored.
    pub fn add(&mut self, letter: Option<char>, path: PathBuf, cx: &mut Context<Self>) -> Option<MarkerAdded> {
        let added = self.list.add(letter, path)?;
        if !matches!(added, MarkerAdded::AlreadyMarked(_)) {
            self.changed(cx);
        }
        Some(added)
    }

    pub fn remove(&mut self, id: MarkerId, cx: &mut Context<Self>) {
        if self.list.remove(id) {
            self.changed(cx);
        }
    }

    /// Moves the marker to `index` of the list, or to its end when past it.
    pub fn move_to(&mut self, id: MarkerId, index: usize, cx: &mut Context<Self>) {
        if self.list.move_to(id, index) {
            self.changed(cx);
        }
    }

    /// Gives `letter` to the marker, taking it from the marker that had it;
    /// `None` takes the marker's letter away. Characters other than letters are ignored.
    pub fn set_letter(&mut self, id: MarkerId, letter: Option<char>, cx: &mut Context<Self>) {
        if self.list.set_letter(id, letter) {
            self.changed(cx);
        }
    }

    pub fn set_icon(&mut self, id: MarkerId, icon: String, cx: &mut Context<Self>) {
        if self.list.set_icon(id, icon) {
            self.changed(cx);
        }
    }

    fn changed(&self, cx: &mut Context<Self>) {
        self.save(cx);
        cx.notify();
    }

    /// Writes all the markers to the file, creating its folder if needed,
    /// and tells the other windows.
    fn save(&self, cx: &mut App) {
        let Some(path) = file_path() else { return };
        if let Some(dir) = path.parent()
            && let Err(e) = fs::create_dir_all(dir)
        {
            log::error!("Could not create the folder {}: {e}", dir.display());
            cx.toast(Toast::error("Could not save the markers").details(e.to_string()));
            return;
        }
        if let Err(e) = fs::write(&path, to_text(&self.list.markers)) {
            log::error!("Could not save the markers {}: {e}", path.display());
            cx.toast(Toast::error("Could not save the markers").details(e.to_string()));
            return;
        }
        daemon::broadcast(AppEvent::MarkersChanged, cx);
    }
}

/// The markers and the changes they allow, apart from the file and the app.
#[derive(Debug, Default)]
struct MarkerList {
    markers: Vec<Marker>,
    /// The last id given
    last_id: u64,
}

impl MarkerList {
    fn new_id(&mut self) -> MarkerId {
        self.last_id += 1;
        MarkerId(self.last_id)
    }

    fn position(&self, id: MarkerId) -> Option<usize> {
        self.markers.iter().position(|marker| marker.id == id)
    }

    /// Replaces the markers with `saved`, giving each the id of the marker
    /// with its letter and folder, if there was one, a new id otherwise.
    /// Returns whether anything changed.
    fn adopt(&mut self, saved: Vec<Marker>) -> bool {
        let mut unmatched = self.markers.clone();
        let markers = saved.into_iter().map(|mut marker| {
            let same = unmatched.iter().position(|old| old.letter == marker.letter && old.path == marker.path);
            marker.id = match same {
                Some(index) => unmatched.remove(index).id,
                None => self.new_id(),
            };
            marker
        }).collect::<Vec<_>>();
        if markers == self.markers {
            return false;
        }
        self.markers = markers;
        true
    }

    fn add(&mut self, letter: Option<char>, path: PathBuf) -> Option<MarkerAdded> {
        if letter.is_some_and(|letter| !is_marker_letter(letter)) {
            return None;
        }
        let existing = match letter {
            Some(letter) => self.markers.iter()
                .position(|marker| marker.letter == Some(letter))
                .or_else(|| self.markers.iter().position(|marker| marker.letter.is_none() && marker.path == path)),
            None => {
                let marked = self.markers.iter().find(|marker| marker.path == path);
                return Some(match marked {
                    Some(marker) => MarkerAdded::AlreadyMarked(marker.id),
                    None => MarkerAdded::New(self.push(None, path)),
                });
            }
        };
        Some(match existing {
            Some(index) => {
                let marker = &mut self.markers[index];
                marker.letter = letter;
                marker.path = path;
                MarkerAdded::Updated(marker.id)
            }
            None => MarkerAdded::New(self.push(letter, path)),
        })
    }

    fn push(&mut self, letter: Option<char>, path: PathBuf) -> MarkerId {
        let id = self.new_id();
        self.markers.push(Marker { id, letter, icon: DEFAULT_MARKER_ICON.into(), path });
        id
    }

    fn remove(&mut self, id: MarkerId) -> bool {
        let Some(index) = self.position(id) else { return false };
        self.markers.remove(index);
        true
    }

    fn move_to(&mut self, id: MarkerId, index: usize) -> bool {
        let Some(from) = self.position(id) else { return false };
        let to = index.min(self.markers.len() - 1);
        if from == to {
            return false;
        }
        let marker = self.markers.remove(from);
        self.markers.insert(to, marker);
        true
    }

    fn set_letter(&mut self, id: MarkerId, letter: Option<char>) -> bool {
        if letter.is_some_and(|letter| !is_marker_letter(letter)) {
            return false;
        }
        let Some(index) = self.position(id) else { return false };
        if self.markers[index].letter == letter {
            return false;
        }
        if let Some(letter) = letter
            && let Some(other) = self.markers.iter_mut().find(|marker| marker.letter == Some(letter))
        {
            other.letter = None;
        }
        self.markers[index].letter = letter;
        true
    }

    fn set_icon(&mut self, id: MarkerId, icon: String) -> bool {
        let Some(index) = self.position(id) else { return false };
        if self.markers[index].icon == icon {
            return false;
        }
        self.markers[index].icon = icon;
        true
    }
}

/// Markers use the letters; digits are for the devices.
pub fn is_marker_letter(c: char) -> bool {
    c.is_ascii_alphabetic()
}

fn file_path() -> Option<PathBuf> {
    data_dir().map(|dir| dir.join(MARKERS_FILE))
}

/// The markers of the file, `None` when it doesn't exist. The invalid lines
/// and the errors are shown in a toast; an error gives `Err`.
fn read_file(cx: &mut App) -> Result<Option<Vec<Marker>>, ()> {
    let Some(path) = file_path() else {
        return Err(());
    };
    match read(&path) {
        Ok(Some((markers, invalid_lines))) => {
            if !invalid_lines.is_empty() {
                let message = format!("Ignored {} invalid lines of the markers", invalid_lines.len());
                cx.toast(Toast::warning(message).details(invalid_lines.join("\n")).persistent());
            }
            Ok(Some(markers))
        }
        Ok(None) => Ok(None),
        Err(e) => {
            log::warn!("Could not read the markers {}: {e}", path.display());
            cx.toast(Toast::warning("Could not read the markers").details(e.to_string()).persistent());
            Err(())
        }
    }
}

fn read(path: &Path) -> io::Result<Option<(Vec<Marker>, Vec<String>)>> {
    match fs::read_to_string(path) {
        Ok(source) => {
            let (markers, invalid_lines) = parse(&source);
            Ok(Some((markers, invalid_lines.into_iter().map(str::to_string).collect())))
        }
        Err(e) if e.kind() == ErrorKind::NotFound => Ok(None),
        Err(e) => Err(e),
    }
}

/// Reads one marker per line, in order, along with the invalid lines, which
/// are skipped. Empty lines are ignored, and a letter used twice keeps its
/// first place and its last icon and path. The markers have the default id.
fn parse(source: &str) -> (Vec<Marker>, Vec<&str>) {
    let mut markers: Vec<Marker> = Vec::new();
    let mut invalid_lines = Vec::new();
    for line in source.lines().filter(|line| !line.trim().is_empty()) {
        let Some(marker) = parse_line(line) else {
            log::warn!("Ignoring the invalid marker line \"{line}\"");
            invalid_lines.push(line);
            continue;
        };
        let same_letter = marker.letter.and_then(|letter| markers.iter_mut().find(|m| m.letter == Some(letter)));
        match same_letter {
            Some(existing) => *existing = marker,
            None => markers.push(marker),
        }
    }
    (markers, invalid_lines)
}

/// "d download /home/me/Downloads", or "- download /home/me/Downloads"
/// without a letter. The older lines without the icon
/// ("d /home/me/Downloads") take the default one: a path has a separator, an icon never.
fn parse_line(line: &str) -> Option<Marker> {
    let mut chars = line.chars();
    let letter = match chars.next()? {
        NO_LETTER => None,
        letter if is_marker_letter(letter) => Some(letter),
        _ => return None,
    };
    let rest = chars.as_str().strip_prefix(' ').filter(|rest| !rest.is_empty())?;
    let (icon, path) = match rest.split_once(' ') {
        Some((icon, path)) if !icon.contains(std::path::is_separator) && !path.is_empty() => (icon, path),
        _ => (DEFAULT_MARKER_ICON, rest),
    };
    Some(Marker { id: MarkerId::default(), letter, icon: icon.into(), path: PathBuf::from(path) })
}

fn to_text(markers: &[Marker]) -> String {
    markers
        .iter()
        .map(|marker| format!("{} {} {}\n", marker.letter.unwrap_or(NO_LETTER), marker.icon, marker.path.display()))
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
        Some(Marker { id: MarkerId::default(), letter: Some(letter), icon: icon.into(), path: dir.to_path_buf() })
    })
    .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn marker(letter: Option<char>, icon: &str, path: &str) -> Marker {
        Marker { id: MarkerId::default(), letter, icon: icon.into(), path: PathBuf::from(path) }
    }

    /// A list of the markers of `source`, with their ids.
    fn list(source: &str) -> MarkerList {
        let mut list = MarkerList::default();
        list.adopt(parse(source).0);
        list
    }

    fn id_of(list: &MarkerList, path: &str) -> MarkerId {
        list.markers.iter().find(|marker| marker.path == Path::new(path)).unwrap().id
    }

    fn text(list: &MarkerList) -> String {
        to_text(&list.markers)
    }

    #[test]
    fn parses_letters_icons_and_paths_with_spaces() {
        let (markers, _) = parse("b folder /home/me/My Documents\n\na images /tmp\n");
        assert_eq!(markers, [
            marker(Some('b'), "folder", "/home/me/My Documents"),
            marker(Some('a'), "images", "/tmp"),
        ]);
    }

    #[test]
    fn lines_without_icon_take_the_default() {
        let (markers, _) = parse("b /home/me/My Documents\n- /tmp\n");
        assert_eq!(markers, [
            marker(Some('b'), DEFAULT_MARKER_ICON, "/home/me/My Documents"),
            marker(None, DEFAULT_MARKER_ICON, "/tmp"),
        ]);
    }

    #[test]
    fn markers_without_letter_are_never_merged() {
        let (markers, _) = parse("- folder /a\n- video /a\n");
        assert_eq!(markers, [marker(None, "folder", "/a"), marker(None, "video", "/a")]);
    }

    #[test]
    fn skips_invalid_lines_and_keeps_the_last_duplicate_in_the_first_place() {
        let (markers, invalid_lines) = parse("ab /no-space-after-letter\nc\n /no-letter\n1 /digit\n-/no-space\nd folder /first\ne folder /other\nd video /second\n");
        assert_eq!(markers, [
            marker(Some('d'), "video", "/second"),
            marker(Some('e'), "folder", "/other"),
        ]);
        assert_eq!(invalid_lines, ["ab /no-space-after-letter", "c", " /no-letter", "1 /digit", "-/no-space"]);
    }

    #[test]
    fn text_is_read_back_unchanged() {
        let text = "b bookmark /home/me\n- folder /home/me/My Documents\n";
        assert_eq!(to_text(&parse(text).0), text);
    }

    #[test]
    fn adopting_keeps_the_ids_of_the_same_letter_and_folder() {
        let mut list = list("a folder /a\n- folder /b\nc folder /c\n");
        let (a, b, c) = (id_of(&list, "/a"), id_of(&list, "/b"), id_of(&list, "/c"));
        assert!(a != b && b != c && a != c);

        let changed = list.adopt(parse("- folder /b\na video /a\nc folder /other\n").0);
        assert!(changed);
        assert_eq!(id_of(&list, "/b"), b);
        assert_eq!(id_of(&list, "/a"), a);
        assert_ne!(id_of(&list, "/other"), c);

        let before: Vec<_> = list.markers.iter().map(|m| m.id).collect();
        assert!(!list.adopt(parse("- folder /b\na video /a\nc folder /other\n").0));
        assert_eq!(list.markers.iter().map(|m| m.id).collect::<Vec<_>>(), before);
    }

    #[test]
    fn adding_with_a_letter_reuses_its_marker_or_the_folders_one() {
        let mut list = list("a house /a\n- music /b\n");
        let a = id_of(&list, "/a");
        assert_eq!(list.add(Some('a'), "/new".into()), Some(MarkerAdded::Updated(a)));
        let b = id_of(&list, "/b");
        assert_eq!(list.add(Some('b'), "/b".into()), Some(MarkerAdded::Updated(b)));
        assert!(matches!(list.add(Some('c'), "/c".into()), Some(MarkerAdded::New(_))));
        assert_eq!(list.add(Some('1'), "/d".into()), None);
        assert_eq!(text(&list), "a house /new\nb music /b\nc folder /c\n");
    }

    #[test]
    fn adding_without_a_letter_skips_the_folders_already_marked() {
        let mut list = list("a house /a\n");
        let a = id_of(&list, "/a");
        assert_eq!(list.add(None, "/a".into()), Some(MarkerAdded::AlreadyMarked(a)));
        assert!(matches!(list.add(None, "/b".into()), Some(MarkerAdded::New(_))));
        assert_eq!(text(&list), "a house /a\n- folder /b\n");
    }

    #[test]
    fn removes_and_moves_by_id() {
        let mut list = list("a folder /a\nb folder /b\nc folder /c\n");
        let (a, b, c) = (id_of(&list, "/a"), id_of(&list, "/b"), id_of(&list, "/c"));
        assert!(list.move_to(a, 2));
        assert_eq!(text(&list), "b folder /b\nc folder /c\na folder /a\n");
        assert!(list.move_to(c, 0));
        assert!(list.move_to(c, 99));
        assert!(!list.move_to(c, 2));
        assert_eq!(text(&list), "b folder /b\na folder /a\nc folder /c\n");
        assert!(list.remove(b));
        assert!(!list.remove(b));
        assert_eq!(text(&list), "a folder /a\nc folder /c\n");
    }

    #[test]
    fn a_letter_given_is_taken_from_the_marker_that_had_it() {
        let mut list = list("a folder /a\n- folder /b\n");
        let (a, b) = (id_of(&list, "/a"), id_of(&list, "/b"));
        assert!(list.set_letter(b, Some('a')));
        assert_eq!(text(&list), "- folder /a\na folder /b\n");
        assert!(!list.set_letter(a, Some('!')));
        assert!(list.set_letter(b, None));
        assert!(list.set_icon(a, "video".into()));
        assert!(!list.set_icon(a, "video".into()));
        assert_eq!(text(&list), "- video /a\n- folder /b\n");
    }
}
