use gpui::{div, prelude::*, px, Entity, Styled, Div};
use crate::{colors, components::Tab};

pub struct TabList {
    tabs: Vec<Entity<Tab>>
}

impl TabList {
    pub fn new(tabs: Vec<Entity<Tab>>) -> Self {
        Self {
            tabs: tabs
        }
    }
}

impl Render for TabList {
    fn render(&mut self, window: &mut gpui::Window, cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .flex()
            .flex_row()
            .gap_1()
            .px_1()
            .border_color(colors::BORDER_COLOR)
            .border_b_1()
            .children(
                self.tabs.iter().map(|tab_entity|
                    div()
                        .border_color(colors::BORDER_COLOR)
                        .border_1()
                        .border_b_0()
                        .rounded_sm()
                        .rounded_b(px(0.0))
                        .bg(colors::BACKGROUND)
                        .px_2()
                        .text_size(px(12.0))
                        .child(tab_entity.read(cx).get_name())
                ).collect::<Vec<Div>>()
            )

    }
}
