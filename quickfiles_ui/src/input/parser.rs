use serde_json::Value;
use crate::input::keymap::{Binding, Operator, Target};

/// Result of feeding a key to the parser.
#[derive(Debug, PartialEq)]
pub enum Feed<'a> {
    /// The key is part of a sequence or count still being typed.
    Pending,
    /// A binding was completed.
    Action { name: &'a str, args: Option<&'a Value>, count: Option<usize> },
    /// An operator received its character.
    Operator { operator: Operator, argument: char, count: Option<usize> },
    /// The pending input was discarded (escape or an invalid sequence).
    Cancelled,
    /// The key does not concern the keymap and nothing was pending.
    Unhandled,
}

/// Vim-like input state: a count, the keys of a sequence and an operator
/// waiting for its character.
#[derive(Debug, Default)]
pub struct InputState {
    count: Option<usize>,
    keys: Vec<String>,
    operator: Option<Operator>,
}

impl InputState {
    /// The operator waiting for its character, if any.
    pub fn pending_operator(&self) -> Option<Operator> {
        self.operator
    }

    pub fn is_pending(&self) -> bool {
        self.count.is_some() || !self.keys.is_empty() || self.operator.is_some()
    }

    /// The input typed so far ("5gt"), with named keys in angle brackets ("<ctrl-o>").
    pub fn text(&self) -> String {
        let count = self.count.map(|count| count.to_string()).unwrap_or_default();
        let keys = self.keys
            .iter()
            .map(|key| if key.chars().count() == 1 { key.clone() } else { format!("<{key}>") });
        std::iter::once(count).chain(keys).collect()
    }

    pub fn reset(&mut self) {
        *self = Self::default();
    }

    /// Feeds a key, written as in the keymap ("j", "T", "ctrl-o"), and matches
    /// it against the active bindings.
    pub fn feed<'a>(&mut self, key: &str, bindings: &[&'a Binding]) -> Feed<'a> {
        // Escape cancels the pending input; with nothing pending it is a key like the others
        if key == "escape" && self.is_pending() {
            return self.cancel();
        }

        if let Some(operator) = self.operator {
            let count = self.count;
            self.reset();
            return match single_char(key) {
                Some(argument) => Feed::Operator { operator, argument, count },
                None => Feed::Cancelled,
            };
        }

        // Digits start or extend the count, but "0" alone is a key like the others
        if self.keys.is_empty()
            && let Some(digit) = single_char(key).and_then(|c| c.to_digit(10))
            && (digit != 0 || self.count.is_some())
        {
            let count = self.count.unwrap_or(0);
            self.count = Some(count.saturating_mul(10).saturating_add(digit as usize));
            return Feed::Pending;
        }

        self.keys.push(key.to_string());
        // A longer sequence wins over an exact match: "g" waits if "g t" exists
        let is_prefix = bindings
            .iter()
            .any(|b| b.keys.len() > self.keys.len() && b.keys.starts_with(&self.keys));
        if is_prefix {
            return Feed::Pending;
        }

        match bindings.iter().find(|b| b.keys == self.keys).map(|b| &b.target) {
            Some(Target::Action { name, args }) => {
                let count = self.count;
                self.reset();
                Feed::Action { name, args: args.as_ref(), count }
            }
            Some(Target::Operator(operator)) => {
                // The keys are kept only to be displayed
                self.operator = Some(*operator);
                Feed::Pending
            }
            None => {
                // The key alone means nothing: let it through unless it broke a sequence
                self.keys.pop();
                self.cancel()
            }
        }
    }

    fn cancel(&mut self) -> Feed<'static> {
        let was_pending = self.is_pending();
        self.reset();
        if was_pending { Feed::Cancelled } else { Feed::Unhandled }
    }
}

fn single_char(key: &str) -> Option<char> {
    let mut chars = key.chars();
    match (chars.next(), chars.next()) {
        (Some(c), None) => Some(c),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn bindings() -> Vec<Binding> {
        let action = |keys: &str, name: &str| Binding {
            keys: keys.split(' ').map(str::to_string).collect(),
            target: Target::Action { name: name.to_string(), args: None },
        };
        vec![
            action("j", "Down"),
            action("0", "First"),
            action("g t", "NextTab"),
            Binding { keys: vec!["m".into()], target: Target::Operator(Operator::SetMarker) },
        ]
    }

    fn feed_all<'a>(state: &mut InputState, keys: &str, bindings: &'a [Binding]) -> Vec<Feed<'a>> {
        let refs: Vec<&Binding> = bindings.iter().collect();
        keys.split(' ').map(|k| state.feed(k, &refs)).collect()
    }

    #[test]
    fn single_key() {
        let b = bindings();
        let feeds = feed_all(&mut InputState::default(), "j", &b);
        assert_eq!(feeds, [Feed::Action { name: "Down", args: None, count: None }]);
    }

    #[test]
    fn count_with_multiple_digits() {
        let b = bindings();
        let feeds = feed_all(&mut InputState::default(), "1 2 j", &b);
        assert_eq!(feeds[2], Feed::Action { name: "Down", args: None, count: Some(12) });
    }

    #[test]
    fn zero_alone_is_a_key_but_extends_a_count() {
        let b = bindings();
        let mut state = InputState::default();
        assert_eq!(feed_all(&mut state, "0", &b), [Feed::Action { name: "First", args: None, count: None }]);
        let feeds = feed_all(&mut state, "1 0 j", &b);
        assert_eq!(feeds[2], Feed::Action { name: "Down", args: None, count: Some(10) });
    }

    #[test]
    fn sequence_with_count() {
        let b = bindings();
        let feeds = feed_all(&mut InputState::default(), "5 g t", &b);
        assert_eq!(feeds, [Feed::Pending, Feed::Pending, Feed::Action { name: "NextTab", args: None, count: Some(5) }]);
    }

    #[test]
    fn operator_takes_the_next_character() {
        let b = bindings();
        let feeds = feed_all(&mut InputState::default(), "m a", &b);
        assert_eq!(feeds[1], Feed::Operator { operator: Operator::SetMarker, argument: 'a', count: None });
    }

    #[test]
    fn text_shows_the_pending_input() {
        let b = bindings();
        let mut state = InputState::default();
        feed_all(&mut state, "1 2 g", &b);
        assert_eq!(state.text(), "12g");
        feed_all(&mut state, "escape m", &b);
        assert_eq!(state.text(), "m");
        feed_all(&mut state, "a", &b);
        assert_eq!(state.text(), "");
    }

    #[test]
    fn escape_cancels_only_pending_input() {
        let b = bindings();
        let mut state = InputState::default();
        assert_eq!(feed_all(&mut state, "m escape", &b)[1], Feed::Cancelled);
        assert!(!state.is_pending());
        assert_eq!(feed_all(&mut state, "escape", &b), [Feed::Unhandled]);
    }

    #[test]
    fn escape_runs_its_binding_when_nothing_is_pending() {
        let mut b = bindings();
        b.push(Binding {
            keys: vec!["escape".into()],
            target: Target::Action { name: "ClearSelection".to_string(), args: None },
        });
        let mut state = InputState::default();
        assert_eq!(feed_all(&mut state, "escape", &b), [Feed::Action { name: "ClearSelection", args: None, count: None }]);
        assert_eq!(feed_all(&mut state, "g escape", &b)[1], Feed::Cancelled);
    }

    #[test]
    fn invalid_sequence_is_cancelled_and_unknown_key_is_unhandled() {
        let b = bindings();
        let mut state = InputState::default();
        assert_eq!(feed_all(&mut state, "g x", &b)[1], Feed::Cancelled);
        assert!(!state.is_pending());
        assert_eq!(feed_all(&mut state, "x", &b), [Feed::Unhandled]);
    }
}
