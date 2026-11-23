use gpui::{App, IntoElement, ParentElement, RenderOnce, SharedString, Styled, Window, div};

use crate::structs::ThemeExtension;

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
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = *cx.theme();
        div()
            .flex_none()
            .whitespace_nowrap()
            .px_1()
            .bg(theme.panel_background)
            .rounded_sm()
            .border_1()
            .border_color(theme.border)
            .opacity(if self.visible { 1.0 } else { 0.0 })
            .child(self.key)
    }
}
