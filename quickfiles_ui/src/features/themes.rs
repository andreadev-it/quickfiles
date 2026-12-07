//! The color themes: the one in the configuration is loaded at startup, and
//! the theme picker switches to another one, saving it in the configuration.

use gpui::{AnyElement, App, AppContext, Entity, IntoElement, ParentElement, SharedString, Styled, Window, actions, div, prelude::FluentBuilder};
use quickfiles_core::config::{Config, ConfigError};
use crate::components::{Picker, PickerDelegate, highlighted_text, secondary_text};
use crate::features::fuzzy::{FuzzyMatch, highlight_ranges};
use crate::features::toasts::ToastExtension;
use crate::structs::{StateExtension, Theme, ThemeExtension, Toast};

actions!(quickfiles, [OpenThemePicker]);

/// Before any window is opened, since every view draws with the theme.
pub fn init(theme_name: Option<&str>, cx: &mut App) {
    let theme = load_or_default(theme_name, cx);
    cx.set_global(theme);
}

/// Applies the theme named in a configuration read again, drawing the windows with it.
pub fn reload(theme_name: Option<&str>, cx: &mut App) {
    let theme = load_or_default(theme_name, cx);
    cx.set_theme(theme);
}

/// The theme with that name, or the built-in one when there is no name or the theme has problems.
fn load_or_default(theme_name: Option<&str>, cx: &mut App) -> Theme {
    match theme_name {
        None => Theme::default(),
        Some(name) => Theme::load(name).unwrap_or_else(|e| {
            log::warn!("Ignoring the theme \"{name}\": {e}");
            cx.toast(Toast::warning(format!("The theme \"{name}\" has problems: using the default one")).details(e.to_string()).persistent());
            Theme::default()
        }),
    }
}

/// A theme the picker offers.
pub enum ThemeChoice {
    /// The colors written in the code, which have no file
    BuiltIn,
    File(String),
}

pub struct ThemePicker;

impl PickerDelegate for ThemePicker {
    type Item = ThemeChoice;

    fn title(&self) -> SharedString {
        "Themes".into()
    }

    fn match_text(&self, choice: &ThemeChoice) -> String {
        match choice {
            ThemeChoice::BuiltIn => "default".to_string(),
            ThemeChoice::File(name) => name.clone(),
        }
    }

    // The built-in theme is marked, since a file may have its same name
    fn render_item(&self, choice: &ThemeChoice, item_match: &FuzzyMatch, _: bool, _: &mut Window, cx: &mut App) -> AnyElement {
        let name = self.match_text(choice);
        let ranges = highlight_ranges(&name, &item_match.positions, 0);
        div()
            .flex()
            .flex_row()
            .gap_2()
            .child(highlighted_text(name, ranges, cx))
            .when(matches!(choice, ThemeChoice::BuiltIn), |el| el.child(secondary_text(cx.theme()).child("built-in")))
            .into_any_element()
    }

    fn confirm(&mut self, choice: &ThemeChoice, _: &mut Window, cx: &mut App) {
        select_theme(choice, cx);
    }
}

pub fn new_theme_picker(window: &mut Window, cx: &mut App) -> Entity<Picker<ThemePicker>> {
    let mut choices = vec![ThemeChoice::BuiltIn];
    // The built-in theme can still be chosen
    let note = match Theme::names() {
        Ok(names) => {
            choices.extend(names.into_iter().map(ThemeChoice::File));
            None
        }
        Err(e) => Some(format!("Could not read the themes folder: {e}").into()),
    };
    cx.new(|cx| {
        let mut picker = Picker::with_items(ThemePicker, choices, window, cx);
        picker.set_note(note, cx);
        picker
    })
}

fn select_theme(choice: &ThemeChoice, cx: &mut App) {
    let (theme, name) = match choice {
        ThemeChoice::BuiltIn => (Theme::default(), None),
        ThemeChoice::File(name) => match Theme::load(name) {
            Ok(theme) => (theme, Some(name.clone())),
            Err(e) => {
                log::error!("Could not load the theme \"{name}\": {e}");
                cx.toast(Toast::error(format!("Could not load the theme \"{name}\"")).details(e.to_string()));
                return;
            }
        },
    };
    cx.set_theme(theme);
    cx.state().config.clone().update(cx, |config, cx| {
        config.theme = name.clone();
        cx.notify();
    });
    if let Err(e) = save_theme_name(name) {
        log::error!("Could not save the theme in the configuration: {e}");
        cx.toast(Toast::error("Could not save the theme in the configuration").details(e.to_string()));
    }
}

// Read again from the file, not taken from the app, so that the changes made
// to the file since startup are kept
fn save_theme_name(name: Option<String>) -> Result<(), ConfigError> {
    let mut config = Config::load()?;
    config.theme = name;
    config.save()
}
