use gpui::{App, IntoElement, ParentElement, RenderOnce, Styled, Window, div};

use crate::colors;

/// The key choosing a sidebar row, shown only when `visible`. When hidden
/// it keeps its space, so the rows don't move.
#[derive(IntoElement)]
pub struct KeyHint {
    key: char,
    visible: bool,
}

impl KeyHint {
    pub fn new(key: char, visible: bool) -> Self {
        Self { key, visible }
    }
}

impl RenderOnce for KeyHint {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        div()
            .px_1()
            .bg(colors::BACKGROUND_ALT)
            .rounded_sm()
            .border_1()
            .border_color(colors::BORDER_COLOR)
            .opacity(if self.visible { 1.0 } else { 0.0 })
            .child(self.key.to_string())
    }
}
