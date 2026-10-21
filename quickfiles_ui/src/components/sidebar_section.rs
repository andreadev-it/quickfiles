use gpui::{AnyElement, App, IntoElement, ParentElement, RenderOnce, SharedString, Styled, Window, div};

use crate::colors;

/// A titled section of the sidebar; the caller decides what goes inside.
#[derive(IntoElement)]
pub struct SidebarSection {
    title: SharedString,
    children: Vec<AnyElement>,
}

impl SidebarSection {
    pub fn new(title: impl Into<SharedString>) -> Self {
        Self { title: title.into(), children: Vec::new() }
    }
}

impl ParentElement for SidebarSection {
    fn extend(&mut self, elements: impl IntoIterator<Item = AnyElement>) {
        self.children.extend(elements);
    }
}

impl RenderOnce for SidebarSection {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        div()
            .border_b_1()
            .border_color(colors::BORDER_COLOR)
            .child(
                div()
                    .bg(colors::BACKGROUND_ALT)
                    .px_2()
                    .py_1()
                    .border_b_1()
                    .border_color(colors::BORDER_COLOR)
                    .child(self.title)
            )
            .child(
                div()
                    .min_h_10()
                    .flex()
                    .flex_col()
                    .gap_1()
                    .py_1()
                    .children(self.children)
            )
            .border_b_1()
    }
}
