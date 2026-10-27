use regex::{Regex, RegexBuilder};

/// What the search asks for: an empty text matches every name.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct SearchQuery {
    pub text: String,
    pub ignore_case: bool,
    pub regex: bool,
}

impl SearchQuery {
    /// An invalid regex, often just not finished yet, is matched as plain text.
    pub fn matcher(&self) -> Matcher {
        if self.regex {
            let regex = RegexBuilder::new(&self.text).case_insensitive(self.ignore_case).build();
            if let Ok(regex) = regex {
                return Matcher::Regex(regex);
            }
        }
        if self.ignore_case {
            Matcher::Text { text: self.text.to_lowercase(), ignore_case: true }
        } else {
            Matcher::Text { text: self.text.clone(), ignore_case: false }
        }
    }
}

pub enum Matcher {
    Regex(Regex),
    /// With `ignore_case` the text is already lowercase
    Text { text: String, ignore_case: bool },
}

impl Matcher {
    pub fn matches(&self, name: &str) -> bool {
        match self {
            Self::Regex(regex) => regex.is_match(name),
            Self::Text { text, ignore_case: true } => name.to_lowercase().contains(text.as_str()),
            Self::Text { text, ignore_case: false } => name.contains(text.as_str()),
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
    fn invalid_regex_matches_as_text() {
        assert!(query("a(", true, true).matcher().matches("a(1).txt"));
    }
}
