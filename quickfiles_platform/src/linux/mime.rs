//! The MIME types of the files, as the shared-mime-info database of the
//! desktops tells them from the names.

use std::collections::HashMap;
use std::fs;
use std::path::PathBuf;
use globset::Glob;

#[derive(Default)]
pub struct MimeTypes {
    patterns: Vec<NamePattern>,
    /// The more general types a type is also one of, like XML for SVG
    parents: HashMap<String, Vec<String>>,
    /// The other names of a type
    aliases: HashMap<String, String>,
}

/// The names of the files of a type, like `*.png`.
#[derive(PartialEq)]
struct NamePattern {
    mime: String,
    pattern: String,
    weight: u32,
    case_sensitive: bool,
}

impl MimeTypes {
    pub fn read(data_dirs: &[PathBuf]) -> Self {
        let mut types = Self::default();
        // From the least important folder, as the others can take its patterns back
        for dir in data_dirs.iter().rev() {
            let read = |name: &str| {
                let bytes = fs::read(dir.join("mime").join(name)).unwrap_or_default();
                String::from_utf8_lossy(&bytes).into_owned()
            };
            types.add(&read("globs2"), &read("subclasses"), &read("aliases"));
        }
        types
    }

    /// Adds the content of the files of one folder.
    fn add(&mut self, globs: &str, subclasses: &str, aliases: &str) {
        let mut added: Vec<NamePattern> = Vec::new();
        for line in globs.lines().filter(|line| !line.starts_with('#')) {
            let mut fields = line.split(':');
            let (Some(weight), Some(mime), Some(pattern)) = (fields.next(), fields.next(), fields.next()) else { continue };
            if pattern == "__NOGLOBS__" {
                self.patterns.retain(|known| known.mime != mime);
                continue;
            }
            added.push(NamePattern {
                mime: mime.to_string(),
                pattern: pattern.to_string(),
                weight: weight.parse().unwrap_or(50),
                case_sensitive: fields.next().is_some_and(|flags| flags.split(',').any(|flag| flag == "cs")),
            });
        }
        self.patterns.extend(added);
        let pairs = |text: &str| -> Vec<(String, String)> {
            text.lines().filter_map(|line| line.split_once(' ')).map(|(a, b)| (a.to_string(), b.trim().to_string())).collect()
        };
        for (child, parent) in pairs(subclasses) {
            self.parents.entry(child).or_default().push(parent);
        }
        self.aliases.extend(pairs(aliases));
    }

    /// The types a file with this name can be of: none when it says nothing,
    /// more than one when only the content could tell, as for `.ts`.
    pub fn of_name(&self, name: &str) -> Vec<String> {
        let lowercase = name.to_lowercase();
        let matches: Vec<_> = self.patterns.iter()
            .filter_map(|known| {
                let exact = matches(&known.pattern, name);
                let matched = exact || (!known.case_sensitive && matches(&known.pattern.to_lowercase(), &lowercase));
                // The longest pattern is the most precise: `*.tar.gz` before `*.gz`
                matched.then_some(((known.weight, known.pattern.len(), exact), &known.mime))
            })
            .collect();
        let best = matches.iter().map(|(rank, _)| *rank).max();
        let mut types = Vec::new();
        for (rank, mime) in matches {
            let mime = self.canonical(mime);
            if Some(rank) == best && !types.iter().any(|known| known == mime) {
                types.push(mime.to_string());
            }
        }
        types
    }

    /// `mime` and then the more general types it is also one of, the closest first.
    pub fn with_parents(&self, mime: &str) -> Vec<String> {
        let mut types = vec![self.canonical(mime).to_string()];
        let mut next = 0;
        while let Some(current) = types.get(next).cloned() {
            for parent in self.parents.get(&current).into_iter().flatten() {
                let parent = self.canonical(parent);
                if !types.iter().any(|known| known == parent) {
                    types.push(parent.to_string());
                }
            }
            next += 1;
        }
        // The database leaves this one out
        if mime.starts_with("text/") && !types.iter().any(|known| known == "text/plain") {
            types.push("text/plain".to_string());
        }
        types
    }

    /// The name of the type `mime` may be another name of.
    pub fn canonical<'a>(&'a self, mime: &'a str) -> &'a str {
        self.aliases.get(mime).map_or(mime, String::as_str)
    }
}

fn matches(pattern: &str, name: &str) -> bool {
    const SPECIAL: [char; 3] = ['*', '?', '['];
    // Nearly all of them are an extension or a whole name
    match pattern.strip_prefix('*') {
        Some(end) if !end.contains(SPECIAL) => name.ends_with(end),
        _ if !pattern.contains(SPECIAL) => name == pattern,
        _ => Glob::new(pattern).is_ok_and(|glob| glob.compile_matcher().is_match(name)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn types() -> MimeTypes {
        let mut types = MimeTypes::default();
        types.add(
            "# a comment\n\
             50:image/png:*.png\n50:application/gzip:*.gz\n50:application/x-compressed-tar:*.tar.gz\n\
             50:text/x-csrc:*.c\n50:text/x-c++src:*.C:cs\n50:text/x-readme:README*\n50:text/x-makefile:makefile\n\
             50:video/mp2t:*.ts\n50:text/vnd.trolltech.linguist:*.ts\n\
             10:text/x-low:*.low\n60:text/x-high:*w\n",
            "image/svg+xml application/xml\napplication/xml text/plain\ntext/x-csrc text/plain\n",
            "application/x-gzip application/gzip\ntext/xml application/xml\n",
        );
        types
    }

    #[test]
    fn the_type_comes_from_the_most_precise_pattern() {
        let types = types();
        assert_eq!(types.of_name("photo.PNG"), ["image/png"]);
        assert_eq!(types.of_name("a.gz"), ["application/gzip"]);
        assert_eq!(types.of_name("a.tar.gz"), ["application/x-compressed-tar"]);
        assert_eq!(types.of_name("README.first"), ["text/x-readme"]);
        assert_eq!(types.of_name("Makefile"), ["text/x-makefile"]);
        assert_eq!(types.of_name("a.low"), ["text/x-high"]);
        assert!(types.of_name("data.zzunknown").is_empty());
        assert!(types.of_name("png").is_empty());
    }

    #[test]
    fn the_case_matters_only_where_it_says_so() {
        let types = types();
        assert_eq!(types.of_name("main.c"), ["text/x-csrc"]);
        assert_eq!(types.of_name("main.C"), ["text/x-c++src"]);
    }

    #[test]
    fn a_name_can_leave_more_than_one_type() {
        assert_eq!(types().of_name("a.ts"), ["video/mp2t", "text/vnd.trolltech.linguist"]);
    }

    #[test]
    fn the_parents_follow_the_closest_first() {
        let types = types();
        assert_eq!(types.with_parents("image/svg+xml"), ["image/svg+xml", "application/xml", "text/plain"]);
        assert_eq!(types.with_parents("text/xml")[0], "application/xml");
        assert_eq!(types.with_parents("text/html"), ["text/html", "text/plain"]);
        assert_eq!(types.with_parents("image/png"), ["image/png"]);
    }

    #[test]
    fn a_more_important_folder_can_take_the_patterns_back() {
        let mut types = types();
        types.add("50:image/png:*.mypng\n0:image/png:__NOGLOBS__\n", "", "");
        assert!(types.of_name("a.png").is_empty());
        assert_eq!(types.of_name("a.mypng"), ["image/png"]);
    }
}
