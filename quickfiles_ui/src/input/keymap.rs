use std::collections::HashMap;
use serde::Deserialize;
use serde_json::Value;
use quickfiles_core::json::strip_comments;

/// Context whose bindings are active regardless of focus.
pub const GLOBAL_CONTEXT: &str = "Global";

const OPERATOR_PREFIX: &str = "operator::";

/// Commands that wait for a character before running. Their behavior is fixed:
/// the keymap can only choose which key starts them.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Operator {
    AddMarker,
    GoToMarker,
    DeleteMarker,
}

impl Operator {
    fn from_name(name: &str) -> Option<Self> {
        match name {
            // "SetMarker" is its older name, kept for the keymaps written with it
            "AddMarker" | "SetMarker" => Some(Self::AddMarker),
            "GoToMarker" => Some(Self::GoToMarker),
            "DeleteMarker" => Some(Self::DeleteMarker),
            _ => None,
        }
    }

    /// Name of the action dispatched once the character is typed.
    pub fn action_name(self) -> &'static str {
        match self {
            Self::AddMarker => "markers::AddMarker",
            Self::GoToMarker => "markers::GoToMarker",
            Self::DeleteMarker => "markers::DeleteMarker",
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum Target {
    /// An action name, with the arguments to build it ("count" is overridden by a typed count)
    Action { name: String, args: Option<Value> },
    Operator(Operator),
}

#[derive(Clone, Debug, PartialEq)]
pub struct Binding {
    pub keys: Vec<String>,
    pub target: Target,
}

#[derive(Debug, thiserror::Error)]
pub enum KeymapError {
    #[error("invalid JSON: {0}")]
    Json(#[from] serde_json::Error),
    #[error("unknown action \"{0}\"")]
    UnknownAction(String),
    #[error("unknown operator \"{0}\"")]
    UnknownOperator(String),
}

/// A binding's value as written in the file: a name, or a name with arguments
/// in Zed's style (`["current_folder::SelectNext", { "count": 5 }]`).
#[derive(Deserialize)]
#[serde(untagged)]
enum RawTarget {
    Name(String),
    WithArgs(String, Value),
}

/// Context name → (key sequence → target), as written in the file.
type RawKeymap = HashMap<String, HashMap<String, RawTarget>>;

#[derive(Debug, Default)]
pub struct Keymap {
    contexts: HashMap<String, Vec<Binding>>,
}

impl Keymap {
    /// Parses the given keymap sources in order: a sequence bound by a later
    /// source replaces the same sequence of an earlier one.
    /// `is_action` tells whether an action name is registered.
    pub fn parse(sources: &[&str], is_action: impl Fn(&str) -> bool) -> Result<Self, KeymapError> {
        let mut merged = RawKeymap::new();
        for source in sources {
            let raw: RawKeymap = serde_json::from_str(&strip_comments(source))?;
            for (context, bindings) in raw {
                merged.entry(context).or_default().extend(bindings);
            }
        }

        let mut contexts = HashMap::new();
        for (context, bindings) in merged {
            let bindings = bindings
                .into_iter()
                .map(|(keys, target)| Ok(Binding {
                    keys: keys.split_whitespace().map(str::to_string).collect(),
                    target: parse_target(target, &is_action)?,
                }))
                .collect::<Result<Vec<_>, KeymapError>>()?;
            contexts.insert(context, bindings);
        }
        Ok(Self { contexts })
    }

    pub fn context_names(&self) -> impl Iterator<Item = &str> {
        self.contexts.keys().map(String::as_str)
    }

    /// The keys that run the action `name` without arguments, from the first
    /// of `contexts` that binds it; the shortest when there are several.
    pub fn keys_for(&self, name: &str, contexts: &[&str]) -> Option<&[String]> {
        contexts.iter().filter_map(|context| self.contexts.get(*context)).find_map(|bindings| {
            bindings
                .iter()
                .filter(|binding| matches!(&binding.target, Target::Action { name: bound, args: None } if bound == name))
                .map(|binding| binding.keys.as_slice())
                // The bindings come from a map: without the last key, the choice would change between runs
                .min_by_key(|keys| (keys.len(), keys.concat().len(), keys.concat()))
        })
    }

    /// The action bound to `key` alone in the first of `contexts` that binds
    /// it, with its arguments. Operators and sequences are left out.
    pub fn action_for_key(&self, key: &str, contexts: &[&str]) -> Option<(&str, Option<&Value>)> {
        self.bindings_for(contexts).into_iter().find_map(|binding| match &binding.target {
            Target::Action { name, args } if binding.keys == [key] => Some((name.as_str(), args.as_ref())),
            _ => None,
        })
    }

    /// Bindings of the given contexts, in the same order.
    pub fn bindings_for(&self, contexts: &[&str]) -> Vec<&Binding> {
        contexts
            .iter()
            .filter_map(|context| self.contexts.get(*context))
            .flatten()
            .collect()
    }
}

/// Operators take no arguments: the ones given are ignored.
fn parse_target(target: RawTarget, is_action: impl Fn(&str) -> bool) -> Result<Target, KeymapError> {
    let (name, args) = match target {
        RawTarget::Name(name) => (name, None),
        RawTarget::WithArgs(name, args) => (name, Some(args)),
    };
    if let Some(operator) = name.strip_prefix(OPERATOR_PREFIX) {
        return Operator::from_name(operator)
            .map(Target::Operator)
            .ok_or(KeymapError::UnknownOperator(name));
    }
    if is_action(&name) {
        Ok(Target::Action { name, args })
    } else {
        Err(KeymapError::UnknownAction(name))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn any_action(_: &str) -> bool {
        true
    }

    #[test]
    fn parses_actions_operators_and_comments() {
        let keymap = Keymap::parse(&[r#"
            // a comment
            { "Ctx": { "g t": "tabs::Next", "m": "operator::AddMarker", "M": "operator::SetMarker" } }
        "#], any_action).unwrap();
        let mut bindings = keymap.bindings_for(&["Ctx"]);
        bindings.sort_by_key(|b| b.keys.concat());
        assert_eq!(bindings[0].keys, vec!["M"]);
        assert_eq!(bindings[0].target, Target::Operator(Operator::AddMarker));
        assert_eq!(bindings[2].keys, vec!["m"]);
        assert_eq!(bindings[2].target, Target::Operator(Operator::AddMarker));
        assert_eq!(bindings[1].keys, vec!["g", "t"]);
        assert_eq!(bindings[1].target, Target::Action { name: "tabs::Next".into(), args: None });
    }

    #[test]
    fn later_sources_override_earlier_ones() {
        let keymap = Keymap::parse(&[
            r#"{ "Ctx": { "j": "a::Down", "k": "a::Up" } }"#,
            r#"{ "Ctx": { "j": "a::Other" } }"#,
        ], any_action).unwrap();
        let bindings = keymap.bindings_for(&["Ctx"]);
        assert_eq!(bindings.len(), 2);
        let j = bindings.iter().find(|b| b.keys == ["j"]).unwrap();
        assert_eq!(j.target, Target::Action { name: "a::Other".into(), args: None });
    }

    #[test]
    fn parses_arguments() {
        let keymap = Keymap::parse(&[r#"{ "Ctx": { "J": ["a::Down", { "count": 5 }] } }"#], any_action).unwrap();
        let target = &keymap.bindings_for(&["Ctx"])[0].target;
        let expected = Target::Action { name: "a::Down".into(), args: Some(serde_json::json!({ "count": 5 })) };
        assert_eq!(*target, expected);
    }

    #[test]
    fn finds_the_keys_of_an_action() {
        let keymap = Keymap::parse(&[r#"{
            "Inner": { "j": "a::Down", "down": "a::Down", "J": ["a::Down", { "count": 5 }] },
            "Outer": { "g d": "a::Down", "u": "a::Up" }
        }"#], any_action).unwrap();
        assert_eq!(keymap.keys_for("a::Down", &["Inner", "Outer"]), Some(&["j".to_string()][..]));
        assert_eq!(keymap.keys_for("a::Down", &["Outer"]), Some(&["g".to_string(), "d".to_string()][..]));
        assert_eq!(keymap.keys_for("a::Up", &["Inner", "Outer"]), Some(&["u".to_string()][..]));
        assert_eq!(keymap.keys_for("a::Left", &["Inner", "Outer"]), None);
    }

    #[test]
    fn finds_the_action_of_a_single_key() {
        let keymap = Keymap::parse(&[r#"{
            "Inner": { "down": "a::Down", "g g": "a::Top", "m": "operator::AddMarker" },
            "Outer": { "down": "a::Other", "up": ["a::Up", { "count": 2 }] }
        }"#], any_action).unwrap();
        assert_eq!(keymap.action_for_key("down", &["Inner", "Outer"]), Some(("a::Down", None)));
        let count = serde_json::json!({ "count": 2 });
        assert_eq!(keymap.action_for_key("up", &["Inner", "Outer"]), Some(("a::Up", Some(&count))));
        assert_eq!(keymap.action_for_key("g", &["Inner", "Outer"]), None);
        assert_eq!(keymap.action_for_key("m", &["Inner", "Outer"]), None);
    }

    #[test]
    fn rejects_unknown_names() {
        let unknown_operator = Keymap::parse(&[r#"{ "Ctx": { "x": "operator::Nope" } }"#], any_action);
        assert!(matches!(unknown_operator, Err(KeymapError::UnknownOperator(_))));
        let unknown_action = Keymap::parse(&[r#"{ "Ctx": { "x": "a::Nope" } }"#], |_| false);
        assert!(matches!(unknown_action, Err(KeymapError::UnknownAction(_))));
    }
}
