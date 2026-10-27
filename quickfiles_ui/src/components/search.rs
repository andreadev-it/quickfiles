use gpui::{App, AppContext, Context, Entity, EventEmitter, FocusHandle, Focusable, IntoElement, KeyDownEvent, ParentElement, Render, Styled, Window, div, prelude::*};
use crate::features::filter::SearchQuery;
use crate::components::{SpecialKey, SpecialKeyPressed, TextChanged, TextInput, ToggleButton};

pub struct SearchChanged(pub SearchQuery);

pub struct SearchDismissed;

/// The search stays applied, but leaves the focus.
pub struct SearchConfirmed;

pub struct Search {
    input: Entity<TextInput>,
    ignore_case: bool,
    regex: bool,
}

impl EventEmitter<SearchChanged> for Search {}
impl EventEmitter<SearchDismissed> for Search {}
impl EventEmitter<SearchConfirmed> for Search {}

impl Search {
    pub fn new(cx: &mut Context<Self>) -> Self {
        let input = cx.new(|cx| TextInput::new("", cx));
        cx.subscribe(&input, |this, _, _: &TextChanged, cx| this.emit_changed(cx)).detach();
        cx.subscribe(&input, |_, _, SpecialKeyPressed(key), cx| match key {
            SpecialKey::Enter => cx.emit(SearchConfirmed),
            SpecialKey::Escape => cx.emit(SearchDismissed),
            SpecialKey::Tab => {}
        }).detach();
        Self { input, ignore_case: true, regex: false }
    }

    // The text input leaves alone the keys with ctrl, so they reach here
    fn key_down(&mut self, event: &KeyDownEvent, _: &mut Window, cx: &mut Context<Self>) {
        match event.keystroke.unparse().as_str() {
            "ctrl-i" => self.ignore_case = !self.ignore_case,
            "ctrl-r" => self.regex = !self.regex,
            _ => return,
        }
        cx.stop_propagation();
        self.emit_changed(cx);
    }

    fn emit_changed(&self, cx: &mut Context<Self>) {
        let query = SearchQuery {
            text: self.input.read(cx).text().to_string(),
            ignore_case: self.ignore_case,
            regex: self.regex,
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
        div()
            .on_key_down(cx.listener(Self::key_down))
            .flex()
            .flex_row()
            .items_center()
            .gap_1()
            .child(div().flex_1().child(self.input.clone()))
            .child(ToggleButton::new("ignore_case", "i", self.ignore_case).on_click({
                let view = view.clone();
                move |_, _, cx| view.update(cx, |this, cx| {
                    this.ignore_case = !this.ignore_case;
                    this.emit_changed(cx);
                })
            }))
            .child(ToggleButton::new("regex", "r", self.regex).on_click(move |_, _, cx| view.update(cx, |this, cx| {
                this.regex = !this.regex;
                this.emit_changed(cx);
            })))
    }
}
