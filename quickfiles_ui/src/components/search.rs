use gpui::{App, AppContext, Context, Entity, EventEmitter, FocusHandle, Focusable, Global, IntoElement, KeyDownEvent, ParentElement, Render, Styled, Window, div, prelude::*, rems};
use crate::features::filter::SearchQuery;
use crate::components::{SpecialKey, SpecialKeyPressed, TextChanged, TextInput, button};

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
        cx.subscribe_in(&input, window, |this, _, SpecialKeyPressed(key), window, cx| match key {
            SpecialKey::Enter | SpecialKey::ShiftEnter => cx.emit(SearchConfirmed),
            SpecialKey::Escape => cx.emit(SearchDismissed),
            SpecialKey::Tab if this.replace_input.is_none() => cx.emit(EnterFolderRequested),
            SpecialKey::ShiftTab if this.replace_input.is_none() => cx.emit(ParentFolderRequested),
            SpecialKey::Tab | SpecialKey::ShiftTab => this.focus_replace(window, cx),
        }).detach();
        Self { input, replace_input: None }
    }

    // The text input leaves alone the keys with ctrl, so they reach here
    fn key_down(&mut self, event: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        match event.keystroke.unparse(cx.platform_info().os).as_str() {
            "ctrl-r" => Self::toggle_regex(cx),
            "ctrl-h" => {
                self.toggle_replace(window, cx);
                cx.stop_propagation();
                return;
            }
            _ => return,
        }
        cx.stop_propagation();
        self.emit_changed(cx);
    }

    fn toggle_replace(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.replace_input.take().is_some() {
            window.focus(&self.input.focus_handle(cx), cx);
        } else {
            let replace_input = cx.new(|cx| TextInput::new("", cx));
            cx.subscribe_in(&replace_input, window, |this, input, SpecialKeyPressed(key), window, cx| match key {
                SpecialKey::Enter | SpecialKey::ShiftEnter => {
                    let replacement = input.read(cx).text().to_string();
                    cx.emit(ReplaceRequested { replacement, all: *key == SpecialKey::ShiftEnter });
                }
                SpecialKey::Escape => cx.emit(SearchDismissed),
                SpecialKey::Tab | SpecialKey::ShiftTab => window.focus(&this.input.focus_handle(cx), cx),
            }).detach();
            window.focus(&replace_input.focus_handle(cx), cx);
            self.replace_input = Some(replace_input);
        }
        // The folder highlights the matches only while replacing
        self.emit_changed(cx);
    }

    pub fn is_replacing(&self) -> bool {
        self.replace_input.is_some()
    }

    fn focus_replace(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(replace_input) = &self.replace_input {
            window.focus(&replace_input.focus_handle(cx), cx);
        }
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

        div()
            .on_key_down(cx.listener(Self::key_down))
            .flex()
            .flex_col()
            .child(search_row)
            .children(self.replace_input.clone())
    }
}
