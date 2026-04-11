use gpui::{AppContext, Context, Entity, ParentElement, Render, Styled, div, px};
use crate::{colors, components::{Sidebar, TabList, tab_layout::TabLayout}};

pub struct AppLayout {
    pub tablist_view: Entity<TabList>,
    pub sidebar_view: Entity<Sidebar>,
    pub tablayout_view: Entity<TabLayout>,
}

impl AppLayout {
    pub fn new(cx: &mut Context<Self>) -> Self {
        Self {
            tablist_view: cx.new(|cx| TabList::new(cx)),
            sidebar_view: cx.new(|_| Sidebar::new()),
            tablayout_view: cx.new(|cx| TabLayout::new(cx))
        }
    }
    
}

impl Render for AppLayout {
    fn render(&mut self, _win: &mut gpui::Window, cx: &mut gpui::Context<Self>) -> impl gpui::IntoElement {
        div()
            .flex()
            .flex_row()
            .bg(colors::BACKGROUND)
            .text_color(colors::TEXT_COLOR)
            .text_size(px(12.0))
            .w_full()
            .h_full()
            .child(self.sidebar_view.clone())
            .child(
                div()
                    .flex_grow()
                    .flex()
                    .flex_col()
                    .child(self.tablist_view.clone())
                    .child(self.tablayout_view.clone())
            )
    }
}
