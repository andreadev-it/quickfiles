use std::path::PathBuf;
use gpui::{App, AppContext, Context, Entity, ParentElement, Render, Styled, div, px, rgb};
use crate::{colors, components::{tab_layout::TabLayout, Sidebar, Tab, TabList}};

pub struct AppLayout {
    pub tabs: Vec<Entity<Tab>>,
    pub curtab: usize,
    pub tablist_view: Entity<TabList>,
    pub sidebar_view: Entity<Sidebar>,
    pub tablayout_view: Entity<TabLayout>,
}

impl AppLayout {
    pub fn build(cx: &mut Context<Self>, starting_path: PathBuf) -> Self {
        let tabs = vec![cx.new(|cx| Tab::build(starting_path).unwrap())];
        Self {
            tabs: tabs.clone(),
            curtab: 0,
            tablist_view: cx.new(|cx| TabList::new(tabs.clone())),
            sidebar_view: cx.new(|cx| Sidebar::new()),
            tablayout_view: cx.new(|cx| TabLayout::new(tabs[0].clone(), cx))
        }
    }
}

impl Render for AppLayout {
    fn render(&mut self, window: &mut gpui::Window, cx: &mut gpui::Context<Self>) -> impl gpui::IntoElement {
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
