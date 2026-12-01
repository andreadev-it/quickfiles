use std::ops::Range;
use regex::{NoExpand, Regex, RegexBuilder};

/// What the search asks for: an empty text matches every name.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct SearchQuery {
    pub text: String,
    pub regex: bool,
}

impl SearchQuery {
    /// Plain text, and a regex that is invalid (often just not finished yet),
    /// are matched literally. Smart case: the case matters only if the text has uppercase letters.
    pub fn matcher(&self) -> Matcher {
        let ignore_case = !self.text.chars().any(char::is_uppercase);
        let build = |pattern: &str| RegexBuilder::new(pattern).case_insensitive(ignore_case).build();
        match self.regex.then(|| build(&self.text).ok()).flatten() {
            Some(regex) => Matcher { regex: Some(regex), literal: false },
            None => Matcher { regex: build(&regex::escape(&self.text)).ok(), literal: true },
        }
    }
}

#[derive(Clone, Debug)]
pub struct Matcher {
    // Missing only if even the literal text can't compile, e.g. too long: then everything matches
    regex: Option<Regex>,
    /// Literal text replaces literally: "$1" is not a group
    literal: bool,
}

impl Matcher {
    pub fn matches(&self, name: &str) -> bool {
        self.regex.as_ref().is_none_or(|regex| regex.is_match(name))
    }

    /// Byte ranges of the non-empty matches in `name`.
    pub fn ranges(&self, name: &str) -> Vec<Range<usize>> {
        let Some(regex) = &self.regex else { return Vec::new() };
        regex.find_iter(name).map(|m| m.range()).filter(|range| !range.is_empty()).collect()
    }

    /// `name` with every match replaced; a regex's `replacement` can use its groups.
    pub fn replace(&self, name: &str, replacement: &str) -> String {
        match &self.regex {
            Some(regex) if self.literal => regex.replace_all(name, NoExpand(replacement)).into_owned(),
            Some(regex) => regex.replace_all(name, replacement).into_owned(),
            None => name.to_string(),
        }
    }

    /// The groups `replacement` refers to that the regex doesn't have, as
    /// written: `replace` silently turns them into empty text. A group's name
    /// takes every letter, digit and `_` after `$`, so `$1_` is the group `1_`.
    pub fn missing_groups(&self, replacement: &str) -> Vec<String> {
        let Some(regex) = self.regex.as_ref().filter(|_| !self.literal) else {
            return Vec::new();
        };
        let exists = |name: &str| match name.parse::<usize>() {
            Ok(index) => index < regex.captures_len(),
            Err(_) => regex.capture_names().flatten().any(|group| group == name),
        };
        let mut missing = Vec::new();
        let mut rest = replacement;
        // The slices below cut only next to `$`, `{`, `}` and ASCII name characters: never inside a character
        while let Some(dollar) = rest.find('$') {
            let after = &rest[dollar + 1..];
            // The same rules as `regex`: `$$` is a dollar, an unclosed `${` and a `$` without a name are text
            let (name, written_len) = if after.starts_with('$') {
                ("", 1)
            } else if let Some(braced) = after.strip_prefix('{') {
                match braced.find('}') {
                    Some(end) => (&braced[..end], end + 2),
                    None => ("", 0),
                }
            } else {
                let end = after.find(|c: char| !(c.is_ascii_alphanumeric() || c == '_')).unwrap_or(after.len());
                (&after[..end], end)
            };
            let written = &rest[dollar..dollar + 1 + written_len];
            if !name.is_empty() && !exists(name) && !missing.iter().any(|seen| seen == written) {
                missing.push(written.to_string());
            }
            rest = &after[written_len..];
        }
        missing
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn query(text: &str, regex: bool) -> SearchQuery {
        SearchQuery { text: text.into(), regex }
    }

    #[test]
    fn matches_text_with_smart_case() {
        assert!(query("foto", false).matcher().matches("Foto.JPG"));
        assert!(!query("FOTO", false).matcher().matches("Foto.JPG"));
    }

    #[test]
    fn matches_regex_with_smart_case() {
        assert!(query(r"\.jpg$", true).matcher().matches("Foto.JPG"));
        assert!(!query(r"\.Jpg$", true).matcher().matches("Foto.JPG"));
    }

    #[test]
    fn finds_every_match() {
        assert_eq!(query("doc", false).matcher().ranges("Doc_doc"), vec![0..3, 4..7]);
        assert!(query("", false).matcher().ranges("doc").is_empty());
    }

    #[test]
    fn replaces_with_groups_only_in_regex() {
        assert_eq!(query("doc", false).matcher().replace("Doc_doc", "$1"), "$1_$1");
        assert_eq!(query(r"(\w+)\.txt", true).matcher().replace("note.txt", "${1}.md"), "note.md");
    }

    #[test]
    fn moves_groups_around() {
        let matcher = query(r"log-(\d+).tmp", true).matcher();
        assert_eq!(matcher.replace("log-20260101.tmp", "$1-log.tmp"), "20260101-log.tmp");
    }

    #[test]
    fn finds_missing_groups() {
        let matcher = query(r"(\d\d\d\d)-(\d\d)-(?<day>\d\d)", true).matcher();
        assert_eq!(matcher.missing_groups("$1_$2_$3"), vec!["$1_", "$2_"]);
        assert!(matcher.missing_groups("${1}_${2}_$3 $day $0 $$4 ${5").is_empty());
        assert_eq!(matcher.missing_groups("${4}${month}$4"), vec!["${4}", "${month}", "$4"]);
        assert!(query("doc", false).matcher().missing_groups("$1_").is_empty());
    }

    #[test]
    fn invalid_regex_matches_as_text() {
        assert!(query("a(", true).matcher().matches("a(1).txt"));
    }
}
