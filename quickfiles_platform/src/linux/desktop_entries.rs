//! The applications installed, each described by a `.desktop` file, as the
//! freedesktop desktop entry specification says.

use std::collections::{HashMap, HashSet};
use std::ffi::OsString;
use std::fs;
use std::path::{Path, PathBuf};
use super::environment::{has_program, locale};
use super::thumbnails::file_uri;

#[derive(Debug)]
pub struct DesktopEntry {
    /// The name of its file, like "org.gnome.gedit.desktop"
    pub id: String,
    path: PathBuf,
    pub name: String,
    /// The program and its arguments, with codes like `%f` in place of the files
    command: Vec<String>,
    /// The name of an icon, or its path
    pub icon: Option<String>,
    pub mime_types: Vec<String>,
    /// Left out of the menus, like a second entry of the same application
    pub no_display: bool,
    /// Where it wants to be started
    pub folder: Option<PathBuf>,
}

/// The applications with a window of their own that can be started, by name.
pub fn installed(data_dirs: &[PathBuf]) -> Vec<DesktopEntry> {
    let languages = languages(&locale());
    let mut seen = HashSet::new();
    let mut entries = Vec::new();
    for dir in data_dirs {
        let root = dir.join("applications");
        for (id, path) in desktop_files(&root) {
            // Even when it can't be used, it stands for those with its id in the next folders
            if !seen.insert(id.clone()) {
                continue;
            }
            let Ok(bytes) = fs::read(&path) else { continue };
            entries.extend(parse(&String::from_utf8_lossy(&bytes), id, path, &languages, has_program));
        }
    }
    entries.sort_by_cached_key(|entry| entry.name.to_lowercase());
    entries
}

/// The `.desktop` files in `root` and its subfolders, with their ids: the path
/// from `root`, with dashes between the folders.
fn desktop_files(root: &Path) -> Vec<(String, PathBuf)> {
    let mut files = Vec::new();
    let mut folders = vec![(String::new(), root.to_path_buf())];
    while let Some((prefix, folder)) = folders.pop() {
        let Ok(entries) = fs::read_dir(folder) else { continue };
        for entry in entries.flatten() {
            let Ok(name) = entry.file_name().into_string() else { continue };
            let id = format!("{prefix}{name}");
            if name.ends_with(".desktop") {
                files.push((id, entry.path()));
            } else if entry.file_type().is_ok_and(|kind| kind.is_dir()) {
                folders.push((format!("{id}-"), entry.path()));
            }
        }
    }
    files
}

/// The group, the key and the value of each line that has them.
pub fn key_values(text: &str) -> impl Iterator<Item = (&str, &str, &str)> {
    let mut group = "";
    text.lines().filter_map(move |line| {
        let line = line.trim();
        if let Some(name) = line.strip_prefix('[').and_then(|line| line.strip_suffix(']')) {
            group = name;
            return None;
        }
        let (key, value) = line.split_once('=').filter(|_| !line.starts_with('#'))?;
        Some((group, key.trim_end(), value.trim_start()))
    })
}

/// The items of a value like "a;b;".
pub fn list(value: &str) -> impl Iterator<Item = &str> {
    value.split(';').map(str::trim).filter(|item| !item.is_empty())
}

/// `None` for what can't open a file in a window of its own: an application
/// deleted or not installed, one for the terminal, a link.
fn parse(text: &str, id: String, path: PathBuf, languages: &[String], has_program: impl Fn(&str) -> bool) -> Option<DesktopEntry> {
    let values: HashMap<&str, &str> = key_values(text)
        .filter(|(group, ..)| *group == "Desktop Entry")
        .map(|(_, key, value)| (key, value))
        .collect();
    let is_true = |key: &str| values.get(key) == Some(&"true");
    let string = |key: &str| values.get(key).map(|value| unescape(value)).filter(|value| !value.is_empty());
    if values.get("Type") != Some(&"Application") || is_true("Hidden") || is_true("Terminal") {
        return None;
    }
    let command = split_command(&string("Exec")?)?;
    if !has_program(command.first()?) || string("TryExec").is_some_and(|program| !has_program(&program)) {
        return None;
    }
    let name = languages.iter()
        .find_map(|language| string(&format!("Name[{language}]")))
        .or_else(|| string("Name"))?;
    Some(DesktopEntry {
        id,
        path,
        name,
        command,
        icon: string("Icon"),
        mime_types: values.get("MimeType").map(|value| list(value).map(str::to_string).collect()).unwrap_or_default(),
        no_display: is_true("NoDisplay"),
        folder: string("Path").map(PathBuf::from),
    })
}

/// How a translation for `locale` may be marked, the closest first: for
/// "it_IT.UTF-8", "it_IT" and then "it".
fn languages(locale: &str) -> Vec<String> {
    let (locale, modifier) = locale.split_once('@').map_or((locale, None), |(locale, modifier)| (locale, Some(modifier)));
    let locale = locale.split('.').next().unwrap_or_default();
    let language = locale.split('_').next().unwrap_or_default();
    let mut languages = Vec::new();
    for name in [locale, language] {
        languages.extend(modifier.map(|modifier| format!("{name}@{modifier}")));
        languages.push(name.to_string());
    }
    languages.dedup();
    languages
}

fn unescape(value: &str) -> String {
    let mut text = String::new();
    let mut chars = value.chars();
    while let Some(char) = chars.next() {
        if char != '\\' {
            text.push(char);
            continue;
        }
        match chars.next() {
            Some('s') => text.push(' '),
            Some('n') => text.push('\n'),
            Some('t') => text.push('\t'),
            Some('r') => text.push('\r'),
            Some('\\') | None => text.push('\\'),
            // Not an escape of the values: it may be one of the command
            Some(other) => text.extend(['\\', other]),
        }
    }
    text
}

/// Splits a command like a shell does. `None` when a quote isn't closed.
fn split_command(command: &str) -> Option<Vec<String>> {
    let mut arguments = Vec::new();
    let mut current: Option<String> = None;
    let mut chars = command.chars();
    while let Some(char) = chars.next() {
        match char {
            ' ' | '\t' | '\n' => arguments.extend(current.take()),
            '\'' => {
                let argument = current.get_or_insert_default();
                loop {
                    match chars.next()? {
                        '\'' => break,
                        other => argument.push(other),
                    }
                }
            }
            '"' => {
                let argument = current.get_or_insert_default();
                loop {
                    match chars.next()? {
                        '"' => break,
                        '\\' => match chars.next()? {
                            escaped @ ('"' | '`' | '$' | '\\') => argument.push(escaped),
                            other => argument.extend(['\\', other]),
                        },
                        other => argument.push(other),
                    }
                }
            }
            '\\' => current.get_or_insert_default().push(chars.next()?),
            other => current.get_or_insert_default().push(other),
        }
    }
    arguments.extend(current);
    Some(arguments)
}

/// A part of an argument: some text, or a code like `%f`.
#[derive(Clone, Copy)]
enum Part<'a> {
    Text(&'a str),
    Code(char),
}

fn parts(argument: &str) -> Vec<Part<'_>> {
    let mut parts = Vec::new();
    let mut rest = argument;
    while let Some(percent) = rest.find('%') {
        parts.push(Part::Text(&rest[..percent]));
        let mut after = rest[percent + 1..].chars();
        match after.next() {
            Some('%') | None => parts.push(Part::Text("%")),
            Some(code) => parts.push(Part::Code(code)),
        }
        rest = after.as_str();
    }
    parts.push(Part::Text(rest));
    parts
}

impl DesktopEntry {
    /// The commands that open `files`: one for all of them, or one each when
    /// the application takes a single file.
    pub fn commands(&self, files: &[PathBuf]) -> Vec<Vec<OsString>> {
        let takes = |codes: [char; 2]| {
            self.command.iter().flat_map(|argument| parts(argument)).any(|part| matches!(part, Part::Code(code) if codes.contains(&code)))
        };
        if takes(['F', 'U']) {
            return vec![self.command_for(files)];
        }
        let says_where = takes(['f', 'u']);
        files.iter().map(|file| {
            let mut command = self.command_for(std::slice::from_ref(file));
            if !says_where {
                command.push(file.into());
            }
            command
        }).collect()
    }

    fn command_for(&self, files: &[PathBuf]) -> Vec<OsString> {
        let mut command = Vec::new();
        for argument in &self.command {
            match argument.as_str() {
                "%F" => command.extend(files.iter().map(OsString::from)),
                "%U" => command.extend(files.iter().map(|file| OsString::from(file_uri(file)))),
                "%i" => command.extend(self.icon.iter().flat_map(|icon| ["--icon".into(), icon.into()])),
                // A code with nothing to say leaves no empty argument behind
                _ => command.extend(Some(self.fill_in(argument, files)).filter(|filled| !filled.is_empty() || argument.is_empty())),
            }
        }
        command
    }

    /// `argument` with its codes replaced.
    fn fill_in(&self, argument: &str, files: &[PathBuf]) -> OsString {
        let mut filled = OsString::new();
        for part in parts(argument) {
            match part {
                Part::Text(text) => filled.push(text),
                Part::Code('f' | 'F') => filled.extend(files.first().map(|file| file.as_os_str())),
                Part::Code('u' | 'U') => filled.extend(files.first().map(|file| OsString::from(file_uri(file)))),
                Part::Code('c') => filled.push(&self.name),
                Part::Code('k') => filled.push(&self.path),
                // The others are no longer used
                Part::Code(_) => {}
            }
        }
        filled
    }
}

#[cfg(test)]
pub mod tests {
    use super::*;

    /// An entry of the menus with a name, and the types it opens.
    pub fn entry(id: &str, mime_types: &str) -> DesktopEntry {
        let text = format!("[Desktop Entry]\nType=Application\nName={id}\nExec=app\nMimeType={mime_types}\n");
        parse(&text, id.to_string(), PathBuf::new(), &[], |_| true).unwrap()
    }

    fn parse_lines(lines: &str) -> Option<DesktopEntry> {
        let text = format!("# comment\n[Desktop Entry]\nType=Application\n{lines}\n[Desktop Action new]\nName=New window\nExec=other\n");
        let languages = languages("it_IT.UTF-8");
        parse(&text, "app.desktop".to_string(), PathBuf::from("/apps/app.desktop"), &languages, |program| program != "missing")
    }

    #[test]
    fn an_entry_is_read_in_the_language_of_the_user() {
        let entry = parse_lines("Name=Text editor\nName[it]=Editor di testo\nName[de]=Texteditor\nExec = editor %U\nIcon=editor\nMimeType=text/plain;text/html;\nNoDisplay=true").unwrap();
        assert_eq!(entry.name, "Editor di testo");
        assert_eq!(entry.command, ["editor", "%U"]);
        assert_eq!(entry.icon.as_deref(), Some("editor"));
        assert_eq!(entry.mime_types, ["text/plain", "text/html"]);
        assert!(entry.no_display);
    }

    #[test]
    fn what_cannot_open_a_window_is_left_out() {
        assert!(parse_lines("Name=A\nExec=app").is_some());
        assert!(parse_lines("Name=A\nExec=app\nTerminal=true").is_none());
        assert!(parse_lines("Name=A\nExec=app\nHidden=true").is_none());
        assert!(parse_lines("Name=A\nExec=missing").is_none());
        assert!(parse_lines("Name=A\nExec=app\nTryExec=missing").is_none());
        assert!(parse_lines("Name=A").is_none());
        assert!(parse_lines("Exec=app").is_none());
    }

    #[test]
    fn the_closest_language_comes_first() {
        assert_eq!(languages("it_IT.UTF-8"), ["it_IT", "it"]);
        assert_eq!(languages("sr_RS.UTF-8@latin"), ["sr_RS@latin", "sr_RS", "sr@latin", "sr"]);
        assert_eq!(languages("it"), ["it"]);
    }

    #[test]
    fn a_command_is_split_like_in_a_shell() {
        let split = |value: &str| split_command(&unescape(value));
        assert_eq!(split(r#"app --title "My app"  %f"#).unwrap(), ["app", "--title", "My app", "%f"]);
        assert_eq!(split(r#"sh -c 'a "$1"' "" b\\ c"#).unwrap(), ["sh", "-c", r#"a "$1""#, "", "b c"]);
        assert_eq!(split(r#"app "a\\\\b \\$HOME""#).unwrap(), ["app", r"a\b $HOME"]);
        assert_eq!(split(r#"app "not closed"#), None);
    }

    fn commands(exec: &str, files: &[&str]) -> Vec<Vec<OsString>> {
        let files: Vec<PathBuf> = files.iter().map(PathBuf::from).collect();
        parse_lines(&format!("Name=My app\nIcon=icon\nExec={exec}")).unwrap().commands(&files)
    }

    #[test]
    fn the_files_take_the_place_of_the_codes() {
        assert_eq!(commands("app %F", &["/a b", "/c"]), [["app", "/a b", "/c"]]);
        assert_eq!(commands("app %U --end", &["/a b", "/c"]), [["app", "file:///a%20b", "file:///c", "--end"]]);
        assert_eq!(commands("app --file=%f", &["/a b"]), [["app", "--file=/a b"]]);
        assert_eq!(commands("app @@u %U @@", &["/a"]), [["app", "@@u", "file:///a", "@@"]]);
        assert_eq!(commands("app %i %m %c 100%% %u", &["/a"]), [["app", "--icon", "icon", "My app", "100%", "file:///a"]]);
    }

    #[test]
    fn an_application_for_a_single_file_is_started_once_each() {
        assert_eq!(commands("app %f", &["/a", "/b"]), [["app", "/a"], ["app", "/b"]]);
        assert_eq!(commands("app", &["/a", "/b"]), [["app", "/a"], ["app", "/b"]]);
        // Not a code, but a percent sign
        assert_eq!(commands("app %%f", &["/a"]), [["app", "%f", "/a"]]);
    }
}
