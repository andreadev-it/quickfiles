use gpui::{div, px, ParentElement, Render, Styled};

use crate::colors;

pub struct Sidebar;

impl Sidebar {
    pub fn new() -> Self {
        Self
    }
}

impl Render for Sidebar {
    fn render(&mut self, window: &mut gpui::Window, cx: &mut gpui::Context<Self>) -> impl gpui::IntoElement {
        div()
            .flex_basis(px(150.0))
            .border_r_1()
            .border_color(colors::BORDER_COLOR)
            .child("Sidebar")
    }
}
