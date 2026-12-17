//! Which applications open a type of file: those that say so, as the user
//! changed them in the `mimeapps.list` files.

use std::collections::HashSet;
use std::path::PathBuf;
use freedesktop_desktop_entry::{DesktopEntry, GenericEntry, current_desktop};
use super::mime::MimeTypes;

/// The `mimeapps.list` files, the most important first: the user's settings,
/// those of the system, and those that come with the applications. In each
/// folder, the file of the running desktop goes before the common one.
pub fn lists(config_dirs: &[PathBuf], data_dirs: &[PathBuf]) -> Vec<GenericEntry> {
    let names: Vec<String> = current_desktop().into_iter().flatten()
        .map(|desktop| format!("{desktop}-mimeapps.list"))
        .chain(["mimeapps.list".to_string()])
        .collect();
    config_dirs.iter().cloned()
        .chain(data_dirs.iter().map(|dir| dir.join("applications")))
        .flat_map(|dir| names.iter().map(move |name| dir.join(name)))
        .filter(|path| path.exists())
        .filter_map(|path| GenericEntry::from_path(&path).inspect_err(|e| log::warn!("Could not read {}: {e}", path.display())).ok())
        .collect()
}

/// The ids `list` has in `group` for a type, under any of its names.
fn ids<'a>(list: &'a GenericEntry, group: &str, mime: &str, mimes: &MimeTypes) -> Vec<&'a str> {
    list.group(group).into_iter()
        .flat_map(|group| &group.0)
        .filter(|(name, _)| mimes.canonical(name.trim()) == mime)
        .flat_map(|(_, ids)| ids.split(';'))
        // The crate's ids have no extension
        .filter_map(|id| id.trim().strip_suffix(".desktop"))
        .collect()
}

/// The applications for a file that can be of these `types`, as its name
/// leaves them. The default one, if any, is the first and is told apart.
pub fn applications_for<'a>(
    types: &[String],
    mimes: &MimeTypes,
    lists: &[GenericEntry],
    entries: &'a [DesktopEntry],
) -> (Option<&'a DesktopEntry>, Vec<&'a DesktopEntry>) {
    let entry = |id: &str| entries.iter().find(|entry| entry.id() == id);
    let mut found = Vec::new();
    let mut removed = HashSet::new();
    let mut default = None;
    // Which type it is decides the default, and here it isn't known
    let mut default_known = types.len() != 1;
    for mime in types.iter().flat_map(|mime| mimes.with_parents(mime)) {
        let chosen = lists.iter().flat_map(|list| ids(list, "Default Applications", &mime, mimes)).find_map(entry);
        let mut of_type = Vec::new();
        for list in lists {
            let added = ids(list, "Added Associations", &mime, mimes).into_iter().filter(|id| !removed.contains(id));
            of_type.extend(added.filter_map(entry));
            removed.extend(ids(list, "Removed Associations", &mime, mimes));
        }
        of_type.extend(entries.iter().filter(|entry| {
            !removed.contains(entry.id()) && entry.mime_type().is_some_and(|types| types.iter().any(|known| mimes.canonical(known) == mime))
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
    found.retain(|entry: &&DesktopEntry| seen.insert(entry.id()));
    // A hidden entry can stand for an application already listed, like the
    // one Okular has for each type: it would show it twice
    let shown: HashSet<_> = found.iter().filter(|entry| !entry.no_display()).map(|entry| entry.desktop_entry("Name")).collect();
    found.retain(|entry| !entry.no_display() || !shown.contains(&entry.desktop_entry("Name")) || default == Some(*entry));
    (default, found)
}

#[cfg(test)]
mod tests {
    use super::super::desktop_entries::tests;
    use super::*;

    /// An application of the menus, and the types it opens.
    fn entry(id: &str, mime_types: &str) -> DesktopEntry {
        tests::entry(id, &format!("Name={id}\nExec=app\nMimeType={mime_types}"))
    }

    fn names(types: &[&str], lists: &[&str], entries: &[DesktopEntry]) -> (Option<String>, Vec<String>) {
        let mimes = MimeTypes::default();
        let lists: Vec<_> = lists.iter().map(|text| GenericEntry::from_str("mimeapps.list", text).unwrap()).collect();
        let types: Vec<String> = types.iter().map(ToString::to_string).collect();
        let (default, found) = applications_for(&types, &mimes, &lists, entries);
        (default.map(|entry| entry.id().to_string()), found.iter().map(|entry| entry.id().to_string()).collect())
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
        let user = "[Default Applications]\ntext/plain=gone.desktop;\n";
        let system = "[Default Applications]\ntext/plain=gone.desktop;notes.desktop;editor.desktop;\n";
        assert_eq!(names(&["text/plain"], &[user, system], &entries()), (Some("notes".into()), vec!["notes".into(), "editor".into()]));
        // It needs not say that it opens the type
        assert_eq!(names(&["text/plain"], &["[Default Applications]\ntext/plain=photos.desktop"], &entries()).1, ["photos", "editor", "notes"]);
    }

    #[test]
    fn the_default_of_a_parent_counts_only_without_applications_of_the_type() {
        let list = "[Default Applications]\ntext/plain=editor.desktop\n";
        assert_eq!(names(&["text/html"], &[list], &entries()).0, None);
        assert_eq!(names(&["text/csv"], &[list], &entries()).0, Some("editor".into()));
    }

    #[test]
    fn no_default_when_the_type_is_uncertain() {
        let list = "[Default Applications]\nimage/png=photos.desktop\n";
        assert_eq!(names(&["image/png", "text/plain"], &[list], &entries()), (None, vec!["photos".into(), "editor".into(), "notes".into()]));
    }

    #[test]
    fn a_hidden_entry_of_an_application_listed_goes_away() {
        let mut entries = entries();
        entries.push(tests::entry("pdf", "Name=notes\nExec=app\nMimeType=application/pdf;text/plain;\nNoDisplay=true"));
        assert_eq!(names(&["text/plain"], &[], &entries).1, ["editor", "notes"]);
        assert_eq!(names(&["application/pdf"], &[], &entries).1, ["pdf"]);
        // Unless it's the default
        assert_eq!(names(&["text/plain"], &["[Default Applications]\ntext/plain=pdf.desktop"], &entries), (Some("pdf".into()), vec!["pdf".into(), "editor".into(), "notes".into()]));
    }

    #[test]
    fn the_user_adds_and_removes_applications() {
        let user = "[Added Associations]\ntext/plain=photos.desktop;\n[Removed Associations]\ntext/plain=editor.desktop;browser.desktop;\n";
        let system = "[Added Associations]\ntext/plain=browser.desktop;\n";
        assert_eq!(names(&["text/plain"], &[user, system], &entries()).1, ["photos", "notes"]);
    }
}
