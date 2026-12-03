use gpui::{App, IntoElement, ParentElement, RenderOnce, SharedString, Styled, Window, div, prelude::*, rems};

use crate::components::icon;
use crate::structs::ThemeExtension;

/// A key or key sequence ("a", "gt", "ctrl-o"), shown only when `visible`.
/// When hidden it keeps its space, so the elements around it don't move.
/// The arrow keys are drawn as icons: the fonts' arrows leave uneven space around them.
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
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = *cx.theme();
        let content = match key_icon(&self.key) {
            Some(name) => icon(name).size(rems(0.75)).into_any_element(),
            None => self.key.into_any_element(),
        };
        div()
            .flex()
            .flex_none()
            .items_center()
            // An icon alone would make it shorter than the keys written as text
            .h(window.line_height())
            .whitespace_nowrap()
            .px_1()
            .bg(theme.panel_background)
            .rounded_sm()
            .border_1()
            .border_color(theme.border)
            .opacity(if self.visible { 1.0 } else { 0.0 })
            .child(content)
    }
}

fn key_icon(key: &str) -> Option<&'static str> {
    match key {
        "up" => Some("arrow-up"),
        "down" => Some("arrow-down"),
        _ => None,
    }
}
