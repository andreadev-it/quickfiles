//! The command palette: a picker of the actions available where the focus is,
//! with the keys that run them, the ones used last first.
//!
//! The commands used are remembered in a file of the data folder, one id per
//! line, the last used first. The file is the only copy: it is read when the
//! palette opens, so every window sees the same list.

use std::fs;
use std::io::ErrorKind;
use std::path::PathBuf;
use quickfiles_core::paths::data_dir;
use gpui::{Action, AnyElement, App, AppContext, Entity, FocusHandle, IntoElement, ParentElement, SharedString, Styled, Window, actions, div};
use crate::components::{OrderStrategy, Picker, PickerDelegate, highlighted_text, secondary_text};
use crate::features::fuzzy::{FuzzyMatch, highlight_ranges};
use crate::input::keys_for_action;
use crate::structs::ThemeExtension;

actions!(quickfiles, [OpenCommandPalette]);

const RECENT_FILE: &str = "recent_commands";
const MAX_RECENT: usize = 50;

pub struct Command {
    /// Tells the command apart in the recent ones: the action's name, followed
    /// by its arguments as JSON for the commands that will have them
    /// (`current_folder::SortBy {"key":"size"}`)
    id: String,
    action: Box<dyn Action>,
    label: String,
    keys: Option<String>,
}

pub struct CommandPalette {
    /// Focused when the palette opened: its actions are the ones listed, and they run on it
    target: Option<FocusHandle>,
}

impl PickerDelegate for CommandPalette {
    type Item = Command;

    fn title(&self) -> SharedString {
        "Commands".into()
    }

    fn match_text(&self, command: &Command) -> String {
        command.label.clone()
    }

    fn order_strategy(&self) -> OrderStrategy {
        OrderStrategy::PreserveWhenUnfiltered
    }

    fn render_item(&self, command: &Command, item_match: &FuzzyMatch, _: bool, _: &mut Window, cx: &mut App) -> AnyElement {
        let ranges = highlight_ranges(&command.label, &item_match.positions, 0);
        div()
            .flex()
            .flex_row()
            .items_center()
            .justify_between()
            .gap_2()
            .overflow_hidden()
            .whitespace_nowrap()
            .child(highlighted_text(command.label.clone(), ranges, cx))
            .children(command.keys.clone().map(|keys| secondary_text(cx.theme()).flex_none().child(keys)))
            .into_any_element()
    }

    // Not from the focused element, which is the palette's query: the actions
    // of the element the palette was opened from wouldn't reach it
    fn confirm(&mut self, command: &Command, window: &mut Window, cx: &mut App) {
        save_recent(&with_recent(load_recent(), &command.id));
        match &self.target {
            Some(target) => target.dispatch_action(command.action.as_ref(), window, cx),
            None => window.dispatch_action(command.action.boxed_clone(), cx),
        }
    }
}

/// A palette of the actions available from the focused element: to be made
/// before the palette takes the focus. Actions that need arguments are left out.
/// The ones used last come first, in the order of use, then the others by name.
pub fn new_command_palette(window: &mut Window, cx: &mut App) -> Entity<Picker<CommandPalette>> {
    let target = window.focused(cx);
    let mut commands: Vec<Command> = window
        .available_actions(cx)
        .into_iter()
        .filter(|action| !action.partial_eq(&OpenCommandPalette))
        .map(|action| Command {
            id: action.name().to_string(),
            label: action_label(action.name()),
            keys: keys_for_action(action.name(), window, cx),
            action,
        })
        .collect();
    let recent = load_recent();
    commands.sort_by_cached_key(|command| {
        let use_order = recent.iter().position(|id| *id == command.id).unwrap_or(usize::MAX);
        (use_order, command.label.clone())
    });
    cx.new(|cx| Picker::with_items(CommandPalette { target }, commands, window, cx))
}

/// "current_folder::GoToTop" → "Current folder: go to top". The app's own
/// namespace, "quickfiles", is left out.
fn action_label(name: &str) -> String {
    let (namespace, action) = name.rsplit_once("::").unwrap_or(("", name));
    let mut words = String::new();
    for c in action.chars() {
        if c.is_uppercase() && !words.is_empty() {
            words.push(' ');
        }
        words.extend(c.to_lowercase());
    }
    let label = match namespace {
        "" | "quickfiles" => words,
        namespace => format!("{}: {words}", namespace.replace('_', " ")),
    };
    let mut chars = label.chars();
    match chars.next() {
        Some(first) => first.to_uppercase().chain(chars).collect(),
        None => label,
    }
}

fn recent_file() -> Option<PathBuf> {
    data_dir().map(|dir| dir.join(RECENT_FILE))
}

/// The ids of the commands used last, the last first; none if the file can't be read.
fn load_recent() -> Vec<String> {
    let Some(path) = recent_file() else { return Vec::new() };
    match fs::read_to_string(&path) {
        Ok(text) => parse_recent(&text),
        Err(e) if e.kind() == ErrorKind::NotFound => Vec::new(),
        Err(e) => {
            log::warn!("Could not read the recent commands {}: {e}", path.display());
            Vec::new()
        }
    }
}

/// Losing the order of the commands is not worth bothering the user: only logged.
fn save_recent(recent: &[String]) {
    let Some(path) = recent_file() else { return };
    let text: String = recent.iter().map(|id| format!("{id}\n")).collect();
    let result = match path.parent() {
        Some(dir) => fs::create_dir_all(dir).and_then(|()| fs::write(&path, text)),
        None => fs::write(&path, text),
    };
    if let Err(e) = result {
        log::warn!("Could not save the recent commands {}: {e}", path.display());
    }
}

fn parse_recent(text: &str) -> Vec<String> {
    text.lines().map(str::trim).filter(|line| !line.is_empty()).map(str::to_string).collect()
}

/// `recent` with `id` moved, or added, to the top, and at most `MAX_RECENT` ids.
fn with_recent(mut recent: Vec<String>, id: &str) -> Vec<String> {
    recent.retain(|other| other != id);
    recent.insert(0, id.to_string());
    recent.truncate(MAX_RECENT);
    recent
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_command_used_goes_to_the_top_once() {
        let recent = parse_recent("a::One\n\nb::Two\n");
        assert_eq!(with_recent(recent.clone(), "b::Two"), ["b::Two", "a::One"]);
        assert_eq!(with_recent(recent, "c::Three"), ["c::Three", "a::One", "b::Two"]);
    }

    #[test]
    fn keeps_at_most_the_limit() {
        let recent: Vec<String> = (0..MAX_RECENT).map(|n| format!("a::N{n}")).collect();
        let recent = with_recent(recent, "b::New");
        assert_eq!(recent.len(), MAX_RECENT);
        assert_eq!(recent.first().map(String::as_str), Some("b::New"));
        assert!(!recent.contains(&format!("a::N{}", MAX_RECENT - 1)));
    }

    #[test]
    fn labels_actions_by_their_names() {
        assert_eq!(action_label("current_folder::GoToTop"), "Current folder: go to top");
        assert_eq!(action_label("quickfiles::OpenFilePicker"), "Open file picker");
        assert_eq!(action_label("Plain"), "Plain");
    }
}
