//! The command palette: a picker of the actions available where the focus is,
//! with the keys that run them, the ones used last first.

use gpui::{Action, AnyElement, App, AppContext, Entity, FocusHandle, IntoElement, ParentElement, SharedString, Styled, Window, actions, div};
use crate::components::{OrderStrategy, Picker, PickerDelegate, highlighted_text, secondary_text};
use crate::features::fuzzy::{FuzzyMatch, highlight_ranges};
use crate::features::recent::{RecentList, use_order};
use crate::input::keys_for_action;
use crate::structs::ThemeExtension;

actions!(quickfiles, [OpenCommandPalette]);

const RECENT_COMMANDS: RecentList = RecentList::new("recent_commands", 50);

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
        RECENT_COMMANDS.add(&command.id);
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
    let recent = RECENT_COMMANDS.load();
    commands.sort_by_cached_key(|command| (use_order(&recent, &command.id), command.label.clone()));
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn labels_actions_by_their_names() {
        assert_eq!(action_label("current_folder::GoToTop"), "Current folder: go to top");
        assert_eq!(action_label("quickfiles::OpenFilePicker"), "Open file picker");
        assert_eq!(action_label("Plain"), "Plain");
    }
}
