use std::path::PathBuf;
use gpui::{AppContext, Context, Entity, ParentElement, Render, Styled, div, px};
use crate::{colors, components::{tab_layout::TabLayout, Sidebar, TabData, TabList}};

pub struct AppLayout {
    pub tabs: Vec<Entity<TabData>>,
    pub curtab: usize,
    pub tablist_view: Entity<TabList>,
    pub sidebar_view: Entity<Sidebar>,
    pub tablayout_view: Entity<TabLayout>,
}

impl AppLayout {
    pub fn new(cx: &mut Context<Self>, starting_path: PathBuf) -> Self {
        let tabs = vec![cx.new(|_| TabData::new(0, starting_path))];
        Self {
            tabs: tabs.clone(),
            curtab: 0,
            tablist_view: cx.new(|_| TabList::new(tabs.clone())),
            sidebar_view: cx.new(|_| Sidebar::new()),
            tablayout_view: cx.new(|cx| TabLayout::new(tabs[0].clone(), cx))
        }
    }
    
    pub fn add_tab(path: PathBuf) {
        todo!()
    }
    
    pub fn remove_tab() {
        todo!()
    }
}

impl Render for AppLayout {
    fn render(&mut self, _win: &mut gpui::Window, _cx: &mut gpui::Context<Self>) -> impl gpui::IntoElement {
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
