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
    fn invalid_regex_matches_as_text() {
        assert!(query("a(", true).matcher().matches("a(1).txt"));
    }
}
