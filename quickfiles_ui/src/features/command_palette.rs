//! The command palette: a picker of the actions available where the focus is,
//! with the keys that run them.

use gpui::{Action, AnyElement, App, AppContext, Entity, IntoElement, ParentElement, SharedString, Styled, Window, actions, div};
use crate::components::{Picker, PickerDelegate, highlighted_text, secondary_text};
use crate::features::fuzzy::{FuzzyMatch, highlight_ranges};
use crate::input::keys_for_action;
use crate::structs::ThemeExtension;

actions!(quickfiles, [OpenCommandPalette]);

pub struct Command {
    action: Box<dyn Action>,
    label: String,
    keys: Option<String>,
}

pub struct CommandPalette;

impl PickerDelegate for CommandPalette {
    type Item = Command;

    fn title(&self) -> SharedString {
        "Commands".into()
    }

    fn match_text(&self, command: &Command) -> String {
        command.label.clone()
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

    // Deferred until the palette is closed and the focus is back where it was,
    // so that the action reaches the element it was listed for
    fn confirm(&mut self, command: &Command, window: &mut Window, cx: &mut App) {
        let action = command.action.boxed_clone();
        window.defer(cx, move |window, cx| window.dispatch_action(action, cx));
    }
}

/// A palette of the actions available from the focused element: to be made
/// before the palette takes the focus. Actions that need arguments are left out.
pub fn new_command_palette(window: &mut Window, cx: &mut App) -> Entity<Picker<CommandPalette>> {
    let mut commands: Vec<Command> = window
        .available_actions(cx)
        .into_iter()
        .filter(|action| !action.partial_eq(&OpenCommandPalette))
        .map(|action| Command {
            label: action_label(action.name()),
            keys: keys_for_action(action.name(), window, cx),
            action,
        })
        .collect();
    commands.sort_by(|a, b| a.label.cmp(&b.label));
    cx.new(|cx| Picker::with_items(CommandPalette, commands, window, cx))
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
