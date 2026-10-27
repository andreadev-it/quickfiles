use gpui::{App, AppContext, Context, Entity, EventEmitter, FocusHandle, Focusable, IntoElement, Render, Window};
use crate::components::{SpecialKey, SpecialKeyPressed, TextChanged, TextInput};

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
        cx.subscribe(&input, |_, _, SpecialKeyPressed(key), cx| match key {
            SpecialKey::Enter => cx.emit(SearchConfirmed),
            SpecialKey::Escape => cx.emit(SearchDismissed),
            SpecialKey::Tab => {}
        }).detach();
        Self { input }
    }
}

impl Focusable for Search {
    fn focus_handle(&self, cx: &App) -> FocusHandle {
        self.input.focus_handle(cx)
    }
}

impl Render for Search {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        self.input.clone()
    }
}
