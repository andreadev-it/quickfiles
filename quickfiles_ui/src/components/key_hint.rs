use gpui::{App, IntoElement, ParentElement, RenderOnce, SharedString, Styled, Window, div};

use crate::colors;

/// A key or key sequence ("a", "gt", "ctrl-o"), shown only when `visible`.
/// When hidden it keeps its space, so the elements around it don't move.
#[derive(IntoElement)]
pub struct KeyHint {
    key: SharedString,
    visible: bool,
}

impl KeyHint {
    pub fn new(key: impl Into<SharedString>, visible: bool) -> Self {
        Self { key: key.into(), visible }
    }
}

impl RenderOnce for KeyHint {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        div()
            .flex_none()
            .whitespace_nowrap()
            .px_1()
            .bg(colors::BACKGROUND_ALT)
            .rounded_sm()
            .border_1()
            .border_color(colors::BORDER_COLOR)
            .opacity(if self.visible { 1.0 } else { 0.0 })
            .child(self.key)
    }
}
