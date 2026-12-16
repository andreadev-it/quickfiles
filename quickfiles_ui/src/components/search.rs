use gpui::{App, AppContext, Context, Entity, EventEmitter, FocusHandle, Focusable, Global, IntoElement, KeyContext, ParentElement, Render, Styled, Window, actions, div, prelude::*, rems};
use crate::features::filter::SearchQuery;
use crate::components::{KeyNotUsed, TextChanged, TextInput, button};
use crate::input::{self, BOUNDARY_CONTEXT};

/// The keymap context of the search bar: a boundary, so the folder's and the
/// global keys don't run while typing.
const KEY_CONTEXT: &str = "Filter";
/// Inside "Filter" while the replacement is shown, whichever field has the
/// focus: its keys come before the filter's ones.
const REPLACE_KEY_CONTEXT: &str = "Replace";

actions!(filter, [
    /// Goes back to the list, keeping the filter
    Confirm,
    /// Closes the filter
    Dismiss,
    /// Enters the current folder and filters again inside it
    EnterFolder,
    /// Goes to the parent folder and filters again inside it
    GoToParent,
    /// Turns regular expressions on or off
    ToggleRegex,
    /// Shows or hides the replacement
    ToggleReplace,
]);

actions!(replace, [
    /// Replaces in the current item's name; from the filter's field, goes back to the list
    ReplaceCurrent,
    /// Replaces in all the items' names; from the filter's field, goes back to the list
    ReplaceAll,
    /// Moves between the filter's field and the replacement
    SwitchField,
]);

pub struct SearchChanged(pub SearchQuery);

pub struct SearchDismissed;

/// Asks to replace the matches in the current item's name, or in all the items' ones.
pub struct ReplaceRequested {
    pub replacement: String,
    pub all: bool,
}

/// The search stays applied, but leaves the focus.
pub struct SearchConfirmed;

/// Asks to enter the current item, if it is a folder, and search again inside it.
pub struct EnterFolderRequested;

/// Asks to go to the parent folder and search again inside it.
pub struct ParentFolderRequested;

/// Shared by all the searches, so the next one starts in the same mode
#[derive(Default, Clone, Copy)]
struct RegexEnabled(bool);

impl Global for RegexEnabled {}

pub struct Search {
    input: Entity<TextInput>,
    /// Shown below the search, for the text replacing what it finds
    replace_input: Option<Entity<TextInput>>,
}

impl EventEmitter<SearchChanged> for Search {}
impl EventEmitter<SearchDismissed> for Search {}
impl EventEmitter<SearchConfirmed> for Search {}
impl EventEmitter<EnterFolderRequested> for Search {}
impl EventEmitter<ParentFolderRequested> for Search {}
impl EventEmitter<ReplaceRequested> for Search {}

impl Search {
    pub fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let input = cx.new(|cx| TextInput::new("", cx));
        cx.subscribe(&input, |this, _, _: &TextChanged, cx| this.emit_changed(cx)).detach();
        Self::run_unused_keys(&input, window, cx);
        Self { input, replace_input: None }
    }

    /// The keys `input` doesn't use run the bindings of the "Filter" and "Replace" contexts.
    fn run_unused_keys(input: &Entity<TextInput>, window: &mut Window, cx: &mut Context<Self>) {
        cx.subscribe_in(input, window, |_, _, KeyNotUsed(keystroke), window, cx| {
            input::dispatch_key(keystroke, window, cx);
        }).detach();
    }

    fn toggle_replace(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.replace_input.take().is_some() {
            window.focus(&self.input.focus_handle(cx), cx);
        } else {
            let replace_input = cx.new(|cx| TextInput::new("", cx));
            Self::run_unused_keys(&replace_input, window, cx);
            window.focus(&replace_input.focus_handle(cx), cx);
            self.replace_input = Some(replace_input);
        }
        // The folder highlights the matches only while replacing
        self.emit_changed(cx);
    }

    pub fn is_replacing(&self) -> bool {
        self.replace_input.is_some()
    }

    /// Asks to replace when the replacement has the focus; from the filter's
    /// field it goes back to the list, as without the replacement.
    fn replace(&mut self, all: bool, window: &mut Window, cx: &mut Context<Self>) {
        match &self.replace_input {
            Some(input) if input.focus_handle(cx).is_focused(window) => {
                let replacement = input.read(cx).text().to_string();
                cx.emit(ReplaceRequested { replacement, all });
            }
            _ => cx.emit(SearchConfirmed),
        }
    }

    fn switch_field(&mut self, _: &SwitchField, window: &mut Window, cx: &mut Context<Self>) {
        let Some(replace_input) = &self.replace_input else { return };
        let replacement = replace_input.focus_handle(cx);
        let target = if replacement.is_focused(window) { self.input.focus_handle(cx) } else { replacement };
        window.focus(&target, cx);
    }

    fn toggle_regex(cx: &mut App) {
        cx.update_default_global(|RegexEnabled(regex), _| *regex = !*regex);
    }

    fn emit_changed(&self, cx: &mut Context<Self>) {
        let query = SearchQuery {
            text: self.input.read(cx).text().to_string(),
            regex: cx.default_global::<RegexEnabled>().0,
        };
        cx.emit(SearchChanged(query));
        cx.notify();
    }
}

impl Focusable for Search {
    fn focus_handle(&self, cx: &App) -> FocusHandle {
        self.input.focus_handle(cx)
    }
}

impl Render for Search {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let view = cx.entity();
        let search_row = div()
            .flex()
            .flex_row()
            .items_center()
            .gap_1()
            .child(div().flex_1().child(self.input.clone()))
            .child(
                button("regex")
                    .icon("regex")
                    .icon_size(rems(0.7))
                    .toggle_state(cx.default_global::<RegexEnabled>().0)
                    .on_click(move |_, _, cx| view.update(cx, |this, cx| {
                        Self::toggle_regex(cx);
                        this.emit_changed(cx);
                    }))
            );

        let mut key_context = KeyContext::default();
        key_context.add(KEY_CONTEXT);
        key_context.add(BOUNDARY_CONTEXT);
        div()
            .key_context(key_context)
            .on_action(cx.listener(|_, _: &Confirm, _, cx| cx.emit(SearchConfirmed)))
            .on_action(cx.listener(|_, _: &Dismiss, _, cx| cx.emit(SearchDismissed)))
            .on_action(cx.listener(|_, _: &EnterFolder, _, cx| cx.emit(EnterFolderRequested)))
            .on_action(cx.listener(|_, _: &GoToParent, _, cx| cx.emit(ParentFolderRequested)))
            .on_action(cx.listener(|this, _: &ToggleRegex, _, cx| {
                Self::toggle_regex(cx);
                this.emit_changed(cx);
            }))
            .on_action(cx.listener(|this, _: &ToggleReplace, window, cx| this.toggle_replace(window, cx)))
            .on_action(cx.listener(|this, _: &ReplaceCurrent, window, cx| this.replace(false, window, cx)))
            .on_action(cx.listener(|this, _: &ReplaceAll, window, cx| this.replace(true, window, cx)))
            .on_action(cx.listener(Self::switch_field))
            .child(
                // Its own element: contexts of the same one have no order
                div()
                    .when(self.is_replacing(), |el| el.key_context(REPLACE_KEY_CONTEXT))
                    .flex()
                    .flex_col()
                    .child(search_row)
                    .children(self.replace_input.clone())
            )
    }
}
