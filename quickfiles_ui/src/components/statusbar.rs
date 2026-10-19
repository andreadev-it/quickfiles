use gpui::{Context, Entity, IntoElement, ParentElement, Render, Styled, Window, div};
use crate::colors;
use crate::input::{self, InputState};

pub struct StatusBar {
    input_state: Entity<InputState>,
}

impl StatusBar {
    pub fn new(cx: &mut Context<Self>) -> Self {
        let input_state = input::input_state(cx);
        cx.observe(&input_state, |_, _, cx| cx.notify()).detach();
        Self { input_state }
    }
}

impl Render for StatusBar {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .w_full()
            .border_t_1()
            .border_color(colors::BORDER_COLOR)
            .px_1()
            .child(format!("Keys: {}", self.input_state.read(cx).text()))
    }
}
