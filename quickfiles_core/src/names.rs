use std::borrow::Cow;
use std::collections::HashSet;
use crate::files::ItemType;

/// Windows and macOS don't tell "Photo" from "photo", unless the disk is formatted to.
const IGNORES_CASE: bool = cfg!(any(windows, target_os = "macos"));

/// `wanted` when no item of the folder has that name, else the first free one of
/// "name (2).ext", "name (3).ext"... `existing` are the names of all the items of the
/// folder, hidden ones included; `item_type` is what the new item will be.
///
/// The list may be old already: whoever creates the item must still expect the name to be
/// taken, and never overwrite it.
pub fn free_name(existing: impl IntoIterator<Item = impl AsRef<str>>, wanted: &str, item_type: ItemType) -> String {
    find_free_name(existing, wanted, item_type, IGNORES_CASE)
}

fn find_free_name(existing: impl IntoIterator<Item = impl AsRef<str>>, wanted: &str, item_type: ItemType, ignore_case: bool) -> String {
    let (stem, extension) = match item_type {
        ItemType::File => split_extension(wanted),
        // The dot of a folder like "v1.0" starts no extension
        ItemType::Directory => (wanted, ""),
    };
    let start = comparable(stem, ignore_case);
    let taken: HashSet<String> = existing.into_iter()
        .filter_map(|name| {
            let name = comparable(name.as_ref(), ignore_case);
            name.starts_with(&*start).then(|| name.into_owned())
        })
        .collect();

    let mut name = wanted.to_owned();
    let mut number = 2;
    while taken.contains(&*comparable(&name, ignore_case)) {
        name = format!("{stem} ({number}){extension}");
        number += 1;
    }
    name
}

fn split_extension(name: &str) -> (&str, &str) {
    match name.rfind('.') {
        // The dot that starts a hidden file's name starts no extension
        Some(dot) if dot > 0 => name.split_at(dot),
        _ => (name, ""),
    }
}

fn comparable(name: &str, ignore_case: bool) -> Cow<'_, str> {
    if ignore_case {
        // Letter by letter: `str::to_lowercase` changes a letter by those around it,
        // and the same start of two names could come out different
        Cow::Owned(name.chars().flat_map(char::to_lowercase).collect())
    } else {
        Cow::Borrowed(name)
    }
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;
    use crate::files::QuickItem;
    use super::*;

    fn free_file(existing: &[&str], wanted: &str) -> String {
        find_free_name(existing, wanted, ItemType::File, false)
    }

    #[test]
    fn a_free_name_stays_as_it_is() {
        assert_eq!(free_file(&[], "report.zip"), "report.zip");
        assert_eq!(free_file(&["report.docx", "report (2).zip"], "report.zip"), "report.zip");
    }

    #[test]
    fn the_number_goes_before_the_extension() {
        assert_eq!(free_file(&["report.zip"], "report.zip"), "report (2).zip");
        assert_eq!(free_file(&["Makefile"], "Makefile"), "Makefile (2)");
        assert_eq!(free_file(&[".gitignore"], ".gitignore"), ".gitignore (2)");
        assert_eq!(free_file(&[".config.json"], ".config.json"), ".config (2).json");
    }

    #[test]
    fn folders_have_no_extension() {
        assert_eq!(find_free_name(["v1.0"], "v1.0", ItemType::Directory, false), "v1.0 (2)");
    }

    #[test]
    fn the_first_free_number_is_taken() {
        assert_eq!(free_file(&["a.txt", "a (2).txt", "a (3).txt"], "a.txt"), "a (4).txt");
        assert_eq!(free_file(&["a.txt", "a (2).txt", "a (4).txt"], "a.txt"), "a (3).txt");
    }

    /// It could be a year, or anything else.
    #[test]
    fn a_number_already_in_the_name_is_part_of_it() {
        assert_eq!(free_file(&["taxes (2024).pdf"], "taxes (2024).pdf"), "taxes (2024) (2).pdf");
    }

    #[test]
    fn the_case_counts_only_where_the_file_system_minds_it() {
        let existing = ["Città.TXT", "CITTÀ (2).txt"];
        assert_eq!(find_free_name(existing, "città.txt", ItemType::File, true), "città (3).txt");
        assert_eq!(find_free_name(existing, "città.txt", ItemType::File, false), "città.txt");
        // The case of a final sigma depends on the letters around it
        assert_eq!(find_free_name(["ΟΔΟΣ.txt"], "ΟΔΟΣ.txt", ItemType::File, true), "ΟΔΟΣ (2).txt");
    }

    #[test]
    fn the_names_can_come_from_the_items_of_a_folder() {
        let items = ["a.txt", "a (2).txt"].map(|name| QuickItem {
            path: PathBuf::from("folder").join(name),
            item_type: ItemType::File,
            size: 0,
            modified: None,
            created: None,
            hidden: false,
        });
        assert_eq!(free_name(items.iter().map(QuickItem::file_name), "a.txt", ItemType::File), "a (3).txt");
    }
}
