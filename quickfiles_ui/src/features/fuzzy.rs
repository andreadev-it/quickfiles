//! Matching of a query against many texts. Mostly fuzzy, fzf style, with the
//! `nucleo-matcher` crate (the matcher of the Helix editor): the query
//! follows fzf's syntax: spaces separate terms that must all match, `'word`
//! matches exactly, `^start` and `end$` anchor, `!term` excludes. Smart case:
//! the case matters only if the query has uppercase letters.
//!
//! Paths can also be matched by their segments, as zoxide does (`MatchOn::PathSegments`).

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

/// How the query is matched against the texts.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MatchOn {
    /// Fuzzy, on the whole text
    Text,
    /// Fuzzy, preferring the matches right after a path separator
    Path,
    /// As zoxide does: the words of the query, split on spaces, must be in the
    /// path in the same order, each as it is, whatever the case, and the last
    /// one in the last segment, the name of the item itself
    PathSegments,
}

/// Matches `query` against `haystacks`, keeping `limit` matches: the best
/// first, or in the order of `haystacks` if `keep_order`. An empty query
/// matches everything, the shortest texts first unless `keep_order`.
pub fn find_matches<H: Borrow<Utf32String>>(query: &str, haystacks: &[H], limit: usize, match_on: MatchOn, keep_order: bool) -> FuzzyResults {
    if query.trim().is_empty() {
        return if keep_order { all_in_order(haystacks.len(), limit) } else { shortest_first(haystacks, limit) };
    }
    match match_on {
        MatchOn::Text => fuzzy_match(query, haystacks, limit, false, keep_order),
        MatchOn::Path => fuzzy_match(query, haystacks, limit, true, keep_order),
        MatchOn::PathSegments => segments_match(query, haystacks, limit, keep_order),
    }
}

/// All the texts, the first `limit` of them by length.
fn shortest_first<H: Borrow<Utf32String>>(haystacks: &[H], limit: usize) -> FuzzyResults {
    let mut indices: Vec<usize> = (0..haystacks.len()).collect();
    let by_length = |&index: &usize| (haystacks[index].borrow().len(), index);
    // Only the kept ones need sorting
    if indices.len() > limit && limit > 0 {
        indices.select_nth_unstable_by_key(limit - 1, by_length);
    }
    indices.truncate(limit);
    indices.sort_unstable_by_key(by_length);
    let matches = indices.into_iter().map(|index| FuzzyMatch { index, score: 0, positions: Vec::new() }).collect();
    FuzzyResults { matches, total: haystacks.len() }
}

/// Fuzzy matching; `paths` makes the matcher prefer matches after path separators.
fn fuzzy_match<H: Borrow<Utf32String>>(query: &str, haystacks: &[H], limit: usize, paths: bool, keep_order: bool) -> FuzzyResults {
    let pattern = Pattern::parse(query, CaseMatching::Smart, Normalization::Smart);
    if pattern.atoms.is_empty() {
        return if keep_order { all_in_order(haystacks.len(), limit) } else { shortest_first(haystacks, limit) };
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
    if !keep_order {
        scored.sort_unstable_by_key(|&(index, score)| (Reverse(score), haystacks[index].borrow().len(), index));
    }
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

/// zoxide's matching (see `MatchOn::PathSegments`). Without scores, the
/// matches go by length unless `keep_order`.
fn segments_match<H: Borrow<Utf32String>>(query: &str, haystacks: &[H], limit: usize, keep_order: bool) -> FuzzyResults {
    let words: Vec<Vec<char>> = query.split_whitespace().map(|word| word.chars().map(lowercase).collect()).collect();
    let mut matches: Vec<FuzzyMatch> = haystacks
        .iter()
        .enumerate()
        .filter_map(|(index, haystack)| {
            let text: Vec<char> = haystack.borrow().slice(..).chars().map(lowercase).collect();
            let positions = segment_positions(&words, &text)?;
            Some(FuzzyMatch { index, score: 0, positions })
        })
        .collect();
    let total = matches.len();
    if !keep_order {
        matches.sort_unstable_by_key(|m| (haystacks[m.index].borrow().len(), m.index));
    }
    matches.truncate(limit);
    FuzzyResults { matches, total }
}

/// Where `words` are found in `text`, in order, the last one in the last
/// segment; `None` if they aren't. Both are already lowercase.
fn segment_positions(words: &[Vec<char>], text: &[char]) -> Option<Vec<u32>> {
    let last = words.len().checked_sub(1)?;
    let name_start = text.iter().rposition(|&c| std::path::is_separator(c)).map_or(0, |i| i + 1);
    let mut positions = Vec::new();
    let mut from = 0;
    for (index, word) in words.iter().enumerate() {
        // The earliest place of each word leaves the most room to the next ones
        let start_at = if index == last { from.max(name_start) } else { from };
        let found = (start_at..=text.len().checked_sub(word.len())?).find(|&i| text[i..i + word.len()] == word[..])?;
        positions.extend((found..found + word.len()).map(|i| i as u32));
        from = found + word.len();
    }
    Some(positions)
}

/// Lowercase as a single character, so that positions stay those of the text.
fn lowercase(c: char) -> char {
    c.to_lowercase().next().unwrap_or(c)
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

    fn fuzzy(query: &str, texts: &[Utf32String], limit: usize, paths: bool) -> FuzzyResults {
        find_matches(query, texts, limit, if paths { MatchOn::Path } else { MatchOn::Text }, false)
    }

    fn segments(query: &str, texts: &[&str]) -> Vec<usize> {
        matched_indices(&find_matches(query, &haystacks(texts), 10, MatchOn::PathSegments, true))
    }

    #[test]
    fn an_empty_query_keeps_everything_shortest_first() {
        let results = fuzzy("  ", &haystacks(&["bbb", "a", "cc", "d"]), 3, false);
        assert_eq!(matched_indices(&results), [1, 3, 2]);
        assert_eq!(results.total, 4);
    }

    #[test]
    fn matches_letters_in_order_with_gaps() {
        let results = fuzzy("qfm", &haystacks(&["quickfiles/main.rs", "README.md", "mfq"]), 10, true);
        assert_eq!(matched_indices(&results), [0]);
        assert_eq!(results.matches[0].positions, [0, 5, 11]);
    }

    #[test]
    fn better_matches_come_first() {
        let texts = haystacks(&["src/components/item_list.rs", "src/list.rs", "docs/lost.txt"]);
        let results = fuzzy("list", &texts, 10, true);
        assert_eq!(matched_indices(&results), [1, 0]);
        assert_eq!(results.total, 2);
    }

    #[test]
    fn smart_case() {
        let texts = haystacks(&["Readme.md", "readme.md"]);
        assert_eq!(fuzzy("readme", &texts, 10, false).total, 2);
        assert_eq!(matched_indices(&fuzzy("Readme", &texts, 10, false)), [0]);
    }

    #[test]
    fn the_limit_keeps_the_total() {
        let texts = haystacks(&["a1", "a2", "a3", "b"]);
        let results = fuzzy("a", &texts, 2, false);
        assert_eq!(results.matches.len(), 2);
        assert_eq!(results.total, 3);
    }

    #[test]
    fn keeping_the_order_only_filters() {
        let texts = haystacks(&["src/components/item_list.rs", "src/list.rs", "docs/lost.txt"]);
        let results = find_matches("list", &texts, 10, MatchOn::Path, true);
        assert_eq!(matched_indices(&results), [0, 1]);
        assert_eq!(matched_indices(&find_matches("", &texts, 2, MatchOn::Path, true)), [0, 1]);
    }

    #[test]
    fn segments_must_be_in_order_with_the_last_in_the_name() {
        let texts = ["/home/me/Projects/quickfiles", "/home/me/Projects/quickfiles/src", "/home/me/Documents/projects"];
        assert_eq!(segments("quick", &texts), [0]);
        assert_eq!(segments("proj src", &texts), [1]);
        // Each word as it is: no letters skipped
        assert_eq!(segments("qf", &texts), [] as [usize; 0]);
        // Out of order
        assert_eq!(segments("src proj", &texts), [] as [usize; 0]);
        // "doc" is in the path of the third, but not in its name
        assert_eq!(segments("doc", &texts), [] as [usize; 0]);
        assert_eq!(segments("doc proj", &texts), [2]);
    }

    #[test]
    fn segments_ignore_the_case_and_give_the_positions() {
        let results = find_matches("ME QUICK", &haystacks(&["/home/me/quickfiles"]), 10, MatchOn::PathSegments, true);
        // "me" is found first in "home", the earliest place
        assert_eq!(results.matches[0].positions, [3, 4, 9, 10, 11, 12, 13]);
    }

    #[test]
    fn the_last_word_can_follow_the_others_in_the_name() {
        assert_eq!(segments("qui files", &["/a/quickfiles", "/a/files"]), [0]);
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
