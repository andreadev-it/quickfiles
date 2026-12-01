//! Fuzzy matching of a query against many texts, fzf style, with the
//! `nucleo-matcher` crate (the matcher of the Helix editor).
//!
//! The query follows fzf's syntax: spaces separate terms that must all
//! match, `'word` matches exactly, `^start` and `end$` anchor, `!term`
//! excludes. Smart case: the case matters only if the query has uppercase letters.

use std::borrow::Borrow;
use std::cmp::Reverse;
use std::ops::Range;
use nucleo_matcher::pattern::{CaseMatching, Normalization, Pattern};
use nucleo_matcher::{Config, Matcher};

pub use nucleo_matcher::Utf32String;

/// A text that matched the query.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FuzzyMatch {
    /// Position of the text in the list that was searched
    pub index: usize,
    pub score: u32,
    /// Indices of the matched characters (not bytes), ascending
    pub positions: Vec<u32>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct FuzzyResults {
    /// The best matches, best first, at most as many as asked
    pub matches: Vec<FuzzyMatch>,
    /// How many texts matched, including the ones left out of `matches`
    pub total: usize,
}

/// Matches `query` against `haystacks`, keeping the best `limit` matches.
/// An empty query matches everything, the shortest texts first.
/// `paths` makes the matcher prefer matches after path separators.
pub fn fuzzy_match<H: Borrow<Utf32String>>(query: &str, haystacks: &[H], limit: usize, paths: bool) -> FuzzyResults {
    let pattern = Pattern::parse(query, CaseMatching::Smart, Normalization::Smart);
    if pattern.atoms.is_empty() {
        let mut indices: Vec<usize> = (0..haystacks.len()).collect();
        let by_length = |&index: &usize| (haystacks[index].borrow().len(), index);
        // Only the kept ones need sorting
        if indices.len() > limit && limit > 0 {
            indices.select_nth_unstable_by_key(limit - 1, by_length);
        }
        indices.truncate(limit);
        indices.sort_unstable_by_key(by_length);
        let matches = indices.into_iter().map(|index| FuzzyMatch { index, score: 0, positions: Vec::new() }).collect();
        return FuzzyResults { matches, total: haystacks.len() };
    }

    let config = if paths { Config::DEFAULT.match_paths() } else { Config::DEFAULT };
    let mut matcher = Matcher::new(config);
    let mut scored: Vec<(usize, u32)> = haystacks
        .iter()
        .enumerate()
        .filter_map(|(index, haystack)| Some((index, pattern.score(haystack.borrow().slice(..), &mut matcher)?)))
        .collect();
    let total = scored.len();
    // Equal scores: the shorter text first, then the original order
    scored.sort_unstable_by_key(|&(index, score)| (Reverse(score), haystacks[index].borrow().len(), index));
    scored.truncate(limit);

    // Only the kept matches need their positions, which cost more than the score
    let matches = scored
        .into_iter()
        .map(|(index, score)| {
            let mut positions = Vec::new();
            pattern.indices(haystacks[index].borrow().slice(..), &mut matcher, &mut positions);
            positions.sort_unstable();
            positions.dedup();
            FuzzyMatch { index, score, positions }
        })
        .collect();
    FuzzyResults { matches, total }
}

/// The first `limit` of `len` texts, in their order, as for an empty query.
pub fn all_in_order(len: usize, limit: usize) -> FuzzyResults {
    let matches = (0..len.min(limit)).map(|index| FuzzyMatch { index, score: 0, positions: Vec::new() }).collect();
    FuzzyResults { matches, total: len }
}

/// Byte ranges of `text` covering the characters at `positions`, which count
/// from `char_offset` characters before the start of `text` (to highlight a
/// part of the matched text). Adjacent characters make a single range.
pub fn highlight_ranges(text: &str, positions: &[u32], char_offset: usize) -> Vec<Range<usize>> {
    let mut ranges: Vec<Range<usize>> = Vec::new();
    let mut positions = positions.iter().map(|&p| p as usize).filter(|&p| p >= char_offset).map(|p| p - char_offset).peekable();
    for (char_index, (byte_index, c)) in text.char_indices().enumerate() {
        let Some(&next) = positions.peek() else { break };
        if next != char_index {
            continue;
        }
        positions.next();
        let range = byte_index..byte_index + c.len_utf8();
        match ranges.last_mut() {
            Some(last) if last.end == range.start => last.end = range.end,
            _ => ranges.push(range),
        }
    }
    ranges
}

#[cfg(test)]
mod tests {
    use super::*;

    fn haystacks(texts: &[&str]) -> Vec<Utf32String> {
        texts.iter().map(|text| Utf32String::from(*text)).collect()
    }

    fn matched_indices(results: &FuzzyResults) -> Vec<usize> {
        results.matches.iter().map(|m| m.index).collect()
    }

    #[test]
    fn an_empty_query_keeps_everything_shortest_first() {
        let results = fuzzy_match("  ", &haystacks(&["bbb", "a", "cc", "d"]), 3, false);
        assert_eq!(matched_indices(&results), [1, 3, 2]);
        assert_eq!(results.total, 4);
    }

    #[test]
    fn matches_letters_in_order_with_gaps() {
        let results = fuzzy_match("qfm", &haystacks(&["quickfiles/main.rs", "README.md", "mfq"]), 10, true);
        assert_eq!(matched_indices(&results), [0]);
        assert_eq!(results.matches[0].positions, [0, 5, 11]);
    }

    #[test]
    fn better_matches_come_first() {
        let texts = haystacks(&["src/components/item_list.rs", "src/list.rs", "docs/lost.txt"]);
        let results = fuzzy_match("list", &texts, 10, true);
        assert_eq!(matched_indices(&results), [1, 0]);
        assert_eq!(results.total, 2);
    }

    #[test]
    fn smart_case() {
        let texts = haystacks(&["Readme.md", "readme.md"]);
        assert_eq!(fuzzy_match("readme", &texts, 10, false).total, 2);
        assert_eq!(matched_indices(&fuzzy_match("Readme", &texts, 10, false)), [0]);
    }

    #[test]
    fn the_limit_keeps_the_total() {
        let texts = haystacks(&["a1", "a2", "a3", "b"]);
        let results = fuzzy_match("a", &texts, 2, false);
        assert_eq!(results.matches.len(), 2);
        assert_eq!(results.total, 3);
    }

    #[test]
    fn highlights_are_merged_byte_ranges() {
        assert_eq!(highlight_ranges("main.rs", &[0, 1, 5], 0), vec![0..2, 5..6]);
        // "è" takes two bytes
        assert_eq!(highlight_ranges("èa", &[0, 1], 0), vec![0..3]);
    }

    #[test]
    fn highlights_of_a_part_of_the_text() {
        // "src/main.rs": the name starts at character 4
        assert_eq!(highlight_ranges("main.rs", &[0, 4, 5], 4), vec![0..2]);
    }
}
