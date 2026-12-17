//! Which applications open a type of file: those that say so, as the user
//! changed them in the `mimeapps.list` files.

use std::collections::{HashMap, HashSet};
use std::fs;
use std::path::PathBuf;
use super::desktop_entries::{DesktopEntry, key_values, list};
use super::mime::MimeTypes;

/// The ids of some applications, by type
type Ids = HashMap<String, Vec<String>>;

/// The content of a `mimeapps.list`.
#[derive(Default)]
pub struct Associations {
    defaults: Ids,
    added: Ids,
    removed: Ids,
}

impl Associations {
    /// All of them, the most important first: the user's settings, those of
    /// the system, and those that come with the applications. In each folder,
    /// the file of the running desktop goes before the common one.
    pub fn read_all(config_dirs: &[PathBuf], data_dirs: &[PathBuf], desktops: &[String], mimes: &MimeTypes) -> Vec<Self> {
        let names: Vec<String> = desktops.iter()
            .map(|desktop| format!("{desktop}-mimeapps.list"))
            .chain(["mimeapps.list".to_string()])
            .collect();
        config_dirs.iter().cloned()
            .chain(data_dirs.iter().map(|dir| dir.join("applications")))
            .flat_map(|dir| names.iter().map(move |name| dir.join(name)))
            .filter_map(|path| fs::read(path).ok())
            .map(|bytes| Self::parse(&String::from_utf8_lossy(&bytes), mimes))
            .collect()
    }

    fn parse(text: &str, mimes: &MimeTypes) -> Self {
        let mut associations = Self::default();
        for (group, mime, ids) in key_values(text) {
            let of_group = match group {
                "Default Applications" => &mut associations.defaults,
                "Added Associations" => &mut associations.added,
                "Removed Associations" => &mut associations.removed,
                _ => continue,
            };
            of_group.entry(mimes.canonical(mime).to_string()).or_default().extend(list(ids).map(str::to_string));
        }
        associations
    }
}

/// The applications for a file that can be of these `types`, as its name
/// leaves them. The default one, if any, is the first and is told apart.
pub fn applications_for<'a>(
    types: &[String],
    mimes: &MimeTypes,
    associations: &[Associations],
    entries: &'a [DesktopEntry],
) -> (Option<&'a DesktopEntry>, Vec<&'a DesktopEntry>) {
    let entry = |id: &String| entries.iter().find(|entry| entry.id == *id);
    let mut found = Vec::new();
    let mut removed: HashSet<&String> = HashSet::new();
    let mut default = None;
    // Which type it is decides the default, and here it isn't known
    let mut default_known = types.len() != 1;
    for mime in types.iter().flat_map(|mime| mimes.with_parents(mime)) {
        let chosen = associations.iter().filter_map(|from| from.defaults.get(&mime)).flatten().find_map(entry);
        let mut of_type = Vec::new();
        for from in associations {
            let added = from.added.get(&mime).into_iter().flatten().filter(|id| !removed.contains(id));
            of_type.extend(added.filter_map(entry));
            removed.extend(from.removed.get(&mime).into_iter().flatten());
        }
        of_type.extend(entries.iter().filter(|entry| {
            !removed.contains(&entry.id) && entry.mime_types.iter().any(|known| mimes.canonical(known) == mime)
        }));
        // When the type itself has applications, the default one of a more
        // general type isn't what opens the file
        if !default_known && (chosen.is_some() || !of_type.is_empty()) {
            default = chosen;
            default_known = true;
        }
        found.extend(chosen.into_iter().chain(of_type));
    }
    let mut seen = HashSet::new();
    found.retain(|entry: &&DesktopEntry| seen.insert(&entry.id));
    // A hidden entry can stand for an application already listed, like the
    // one Okular has for each type: it would show it twice
    let shown: HashSet<&String> = found.iter().filter(|entry| !entry.no_display).map(|entry| &entry.name).collect();
    found.retain(|entry| !entry.no_display || !shown.contains(&entry.name) || default.is_some_and(|default| default.id == entry.id));
    (default, found)
}

#[cfg(test)]
mod tests {
    use super::super::desktop_entries::tests::entry;
    use super::*;

    fn names(types: &[&str], lists: &[&str], entries: &[DesktopEntry]) -> (Option<String>, Vec<String>) {
        let mimes = MimeTypes::default();
        let associations: Vec<_> = lists.iter().map(|text| Associations::parse(text, &mimes)).collect();
        let types: Vec<String> = types.iter().map(ToString::to_string).collect();
        let (default, found) = applications_for(&types, &mimes, &associations, entries);
        (default.map(|entry| entry.id.clone()), found.iter().map(|entry| entry.id.clone()).collect())
    }

    fn entries() -> Vec<DesktopEntry> {
        vec![entry("browser", "text/html;x-scheme-handler/http"), entry("editor", "text/plain"), entry("notes", "text/plain"), entry("photos", "image/png")]
    }

    #[test]
    fn the_applications_of_the_type_come_before_those_of_its_parents() {
        assert_eq!(names(&["text/html"], &[], &entries()), (None, vec!["browser".into(), "editor".into(), "notes".into()]));
        assert_eq!(names(&["font/ttf"], &[], &entries()), (None, vec![]));
    }

    #[test]
    fn the_default_is_the_first_one_installed() {
        let user = "[Default Applications]\ntext/plain=gone;\n";
        let system = "[Default Applications]\ntext/plain=gone;notes;editor;\n";
        assert_eq!(names(&["text/plain"], &[user, system], &entries()), (Some("notes".into()), vec!["notes".into(), "editor".into()]));
        // It needs not say that it opens the type
        assert_eq!(names(&["text/plain"], &["[Default Applications]\ntext/plain=photos"], &entries()).1, ["photos", "editor", "notes"]);
    }

    #[test]
    fn the_default_of_a_parent_counts_only_without_applications_of_the_type() {
        let list = "[Default Applications]\ntext/plain=editor\n";
        assert_eq!(names(&["text/html"], &[list], &entries()).0, None);
        assert_eq!(names(&["text/csv"], &[list], &entries()).0, Some("editor".into()));
    }

    #[test]
    fn no_default_when_the_type_is_uncertain() {
        let list = "[Default Applications]\nimage/png=photos\n";
        assert_eq!(names(&["image/png", "text/plain"], &[list], &entries()), (None, vec!["photos".into(), "editor".into(), "notes".into()]));
    }

    #[test]
    fn a_hidden_entry_of_an_application_listed_goes_away() {
        let mut entries = entries();
        let mut hidden = entry("pdf", "application/pdf;text/plain");
        hidden.name = "notes".to_string();
        hidden.no_display = true;
        entries.push(hidden);
        assert_eq!(names(&["text/plain"], &[], &entries).1, ["editor", "notes"]);
        assert_eq!(names(&["application/pdf"], &[], &entries).1, ["pdf"]);
        // Unless it's the default
        assert_eq!(names(&["text/plain"], &["[Default Applications]\ntext/plain=pdf"], &entries), (Some("pdf".into()), vec!["pdf".into(), "editor".into(), "notes".into()]));
    }

    #[test]
    fn the_user_adds_and_removes_applications() {
        let user = "[Added Associations]\ntext/plain=photos;\n[Removed Associations]\ntext/plain=editor;browser;\n";
        let system = "[Added Associations]\ntext/plain=browser;\n";
        assert_eq!(names(&["text/plain"], &[user, system], &entries()).1, ["photos", "notes"]);
    }
}
