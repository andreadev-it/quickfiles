//! The applications installed, each described by a `.desktop` file.

use std::collections::HashSet;
use std::env;
use std::ffi::OsString;
use std::path::{Path, PathBuf};
use freedesktop_desktop_entry::{DesktopEntry, Iter};

/// The applications with a window of their own that can be started, by name.
pub fn installed(data_dirs: &[PathBuf], languages: &[String]) -> Vec<DesktopEntry> {
    let mut seen = HashSet::new();
    let mut entries: Vec<_> = Iter::new(data_dirs.iter().map(|dir| dir.join("applications")))
        .filter_map(|path| {
            DesktopEntry::from_path(&path, Some(languages)).inspect_err(|e| log::debug!("Could not read {}: {e}", path.display())).ok()
        })
        // Even when it can't be used, it stands for those with its id in the next folders
        .filter(|entry| seen.insert(entry.id().to_string()))
        .filter(|entry| can_be_started(entry, has_program))
        .collect();
    entries.sort_by_cached_key(|entry| entry.name(languages).map(|name| name.to_lowercase()));
    entries
}

/// Not an application deleted or not installed, one for the terminal, a link.
fn can_be_started(entry: &DesktopEntry, has_program: impl Fn(&str) -> bool) -> bool {
    entry.type_() == Some("Application")
        && entry.desktop_entry("Name").is_some()
        && !entry.hidden()
        && !entry.terminal()
        && entry.parse_exec().is_ok_and(|command| has_program(&command[0]))
        && entry.try_exec().is_none_or(has_program)
}

/// Whether `program`, a path or the name of one in `PATH`, is there.
fn has_program(program: &str) -> bool {
    // Joined to a folder, an absolute path stays as it is
    env::split_paths(&env::var_os("PATH").unwrap_or_default()).any(|dir| dir.join(program).is_file())
}

/// The user's languages, as the translations of the names are marked.
pub fn languages() -> Vec<String> {
    let locale = ["LC_ALL", "LC_MESSAGES", "LANG"].iter().filter_map(|name| env::var(name).ok()).find(|locale| !locale.is_empty());
    locale.map(|locale| languages_of(&locale)).unwrap_or_default()
}

/// For "sr_RS.UTF-8@latin", "sr@latin" and then "sr_RS", which counts as "sr" too.
fn languages_of(locale: &str) -> Vec<String> {
    let (locale, modifier) = locale.split_once('@').map_or((locale, None), |(locale, modifier)| (locale, Some(modifier)));
    let locale = locale.split('.').next().unwrap_or_default();
    let language = locale.split('_').next().unwrap_or_default();
    modifier.map(|modifier| format!("{language}@{modifier}")).into_iter().chain([locale.to_string()]).collect()
}

/// The command of `entry` that opens `file`.
pub fn command(entry: &DesktopEntry, file: &Path, languages: &[String]) -> Option<Vec<OsString>> {
    // A file can be passed as it is where an address is asked for too
    const FILE_CODES: [&str; 4] = ["%f", "%F", "%u", "%U"];
    // The crate fills in only the codes that are a whole argument, not the one
    // in `--file=%f`: it puts "%f" in their place, to fill them in all together
    let mut arguments = entry.parse_exec_with_uris(&["%f"], languages).ok()?;
    if !arguments.iter().any(|argument| FILE_CODES.iter().any(|code| argument.contains(code))) {
        arguments.push("%f".to_string());
    }
    Some(arguments.into_iter().map(|argument| {
        match FILE_CODES.iter().find_map(|code| argument.split_once(code)) {
            Some((before, after)) => [before.as_ref(), file.as_os_str(), after.as_ref()].into_iter().collect(),
            None => argument.into(),
        }
    }).collect())
}

#[cfg(test)]
pub mod tests {
    use super::*;

    /// An application with `lines` in its file.
    pub fn entry(id: &str, lines: &str) -> DesktopEntry {
        let text = format!("[Desktop Entry]\nType=Application\n{lines}\n");
        DesktopEntry::from_str(format!("/apps/{id}.desktop"), &text, None::<&[&str]>).unwrap()
    }

    #[test]
    fn what_cannot_open_a_window_is_left_out() {
        let can_be_started = |lines: &str| can_be_started(&entry("app", lines), |program| program != "missing");
        assert!(can_be_started("Name=A\nExec=app"));
        assert!(!can_be_started("Name=A\nExec=app\nTerminal=true"));
        assert!(!can_be_started("Name=A\nExec=app\nHidden=true"));
        assert!(!can_be_started("Name=A\nExec=missing"));
        assert!(!can_be_started("Name=A\nExec=app\nTryExec=missing"));
        assert!(!can_be_started("Name=A"));
        assert!(!can_be_started("Exec=app"));
    }

    #[test]
    fn the_first_folder_with_an_application_has_the_last_word() {
        let dir = env::temp_dir().join(format!("quickfiles-applications-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let save = |path: &str, lines: &str| {
            let path = dir.join(path);
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(path, format!("[Desktop Entry]\nType=Application\nExec=/bin/sh\n{lines}\n")).unwrap();
        };
        save("user/applications/changed.desktop", "Name=b");
        save("user/applications/deleted.desktop", "Hidden=true");
        save("system/applications/changed.desktop", "Name=Old");
        save("system/applications/deleted.desktop", "Name=Deleted");
        save("system/applications/kde/viewer.desktop", "Name=Viewer\nName[it]=A");
        save("system/applications/broken.desktop", "not a line of these files");

        let languages = ["it_IT".to_string()];
        let entries = installed(&[dir.join("user"), dir.join("missing"), dir.join("system")], &languages);
        let found: Vec<_> = entries.iter().map(|entry| (entry.id(), entry.name(&languages).unwrap())).collect();
        assert_eq!(found, [("kde-viewer", "A".into()), ("changed", "b".into())]);

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn the_closest_language_comes_first() {
        let entry = entry("app", "Name=Files\nName[it]=File\nName[sr]=Датотеке\nName[sr@latin]=Datoteke");
        let name = |locale: &str| entry.name(&languages_of(locale)).unwrap().into_owned();
        assert_eq!(name("it_IT.UTF-8"), "File");
        assert_eq!(name("it"), "File");
        assert_eq!(name("sr_RS.UTF-8"), "Датотеке");
        assert_eq!(name("sr_RS.UTF-8@latin"), "Datoteke");
        assert_eq!(name("it_IT.UTF-8@euro"), "File");
        assert_eq!(name("C"), "Files");
    }

    #[test]
    fn the_file_takes_the_place_of_the_codes() {
        let command = |exec: &str| command(&entry("app", &format!("Name=My app\nExec={exec}")), Path::new("/a b/%f"), &[]).unwrap();
        for code in ["%f", "%F", "%u", "%U"] {
            assert_eq!(command(&format!("app {code} --end")), ["app", "/a b/%f", "--end"]);
            assert_eq!(command(&format!("app --file={code}")), ["app", "--file=/a b/%f"]);
            assert_eq!(command(&format!("app \"{code}\"")), ["app", "/a b/%f"]);
        }
        assert_eq!(command("app @@u %U @@"), ["app", "@@u", "/a b/%f", "@@"]);
        assert_eq!(command("app --title %c"), ["app", "--title", "My app", "/a b/%f"]);
    }
}
