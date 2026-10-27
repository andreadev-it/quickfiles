use std::ops::Range;
use regex::{NoExpand, Regex, RegexBuilder};

/// What the search asks for: an empty text matches every name.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct SearchQuery {
    pub text: String,
    pub ignore_case: bool,
    pub regex: bool,
}

impl SearchQuery {
    /// Plain text, and a regex that is invalid (often just not finished yet),
    /// are matched literally.
    pub fn matcher(&self) -> Matcher {
        let build = |pattern: &str| RegexBuilder::new(pattern).case_insensitive(self.ignore_case).build();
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

    fn query(text: &str, ignore_case: bool, regex: bool) -> SearchQuery {
        SearchQuery { text: text.into(), ignore_case, regex }
    }

    #[test]
    fn matches_text_with_and_without_case() {
        assert!(query("foto", true, false).matcher().matches("Foto.JPG"));
        assert!(!query("foto", false, false).matcher().matches("Foto.JPG"));
    }

    #[test]
    fn matches_regex_with_and_without_case() {
        assert!(query(r"\.jpg$", true, true).matcher().matches("Foto.JPG"));
        assert!(!query(r"\.jpg$", false, true).matcher().matches("Foto.JPG"));
    }

    #[test]
    fn finds_every_match() {
        assert_eq!(query("doc", true, false).matcher().ranges("Doc_doc"), vec![0..3, 4..7]);
        assert!(query("", true, false).matcher().ranges("doc").is_empty());
    }

    #[test]
    fn replaces_with_groups_only_in_regex() {
        assert_eq!(query("doc", true, false).matcher().replace("Doc_doc", "$1"), "$1_$1");
        assert_eq!(query(r"(\w+)\.txt", true, true).matcher().replace("note.txt", "${1}.md"), "note.md");
    }

    #[test]
    fn moves_groups_around() {
        let matcher = query(r"log-(\d+).tmp", true, true).matcher();
        assert_eq!(matcher.replace("log-20260101.tmp", "$1-log.tmp"), "20260101-log.tmp");
    }

    #[test]
    fn invalid_regex_matches_as_text() {
        assert!(query("a(", true, true).matcher().matches("a(1).txt"));
    }
}
