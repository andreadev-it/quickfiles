use gpui::{App, Context, Entity, EventEmitter, FocusHandle, Focusable, IntoElement, KeyDownEvent, ParentElement, Render, Window, div, prelude::*};
use crate::components::{TextChanged, TextInput};

pub struct SearchChanged(pub String);

pub struct SearchDismissed;

/// The search stays applied, but leaves the focus.
pub struct SearchConfirmed;

pub struct Search {
    input: Entity<TextInput>,
}

impl EventEmitter<SearchChanged> for Search {}
impl EventEmitter<SearchDismissed> for Search {}
impl EventEmitter<SearchConfirmed> for Search {}

impl Search {
    pub fn new(cx: &mut Context<Self>) -> Self {
        let input = cx.new(|cx| TextInput::new("", cx));
        cx.subscribe(&input, |_, _, TextChanged(text), cx| cx.emit(SearchChanged(text.clone()))).detach();
        Self { input }
    }

    fn key_down(&mut self, event: &KeyDownEvent, _: &mut Window, cx: &mut Context<Self>) {
        match event.keystroke.unparse().as_str() {
            "escape" => cx.emit(SearchDismissed),
            "enter" => cx.emit(SearchConfirmed),
            _ => return,
        }
        cx.stop_propagation();
    }
}

impl Focusable for Search {
    fn focus_handle(&self, cx: &App) -> FocusHandle {
        self.input.focus_handle(cx)
    }
}

impl Render for Search {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .on_key_down(cx.listener(Self::key_down))
            .child(self.input.clone())
    }
}
