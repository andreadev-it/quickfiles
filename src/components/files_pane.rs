use std::fs::DirEntry;

use gpui::{prelude::*, px, Context, Entity, Styled, StatefulInteractiveElement, FocusHandle, Focusable, ParentElement, Render, div};
use crate::{components::{Item, Tab}, structs::QuickItem};

pub struct FilesPane {
    pub tab: Entity<Tab>,
    pub focus_handle: FocusHandle
}

impl FilesPane {
    pub fn new(tab: Entity<Tab>, cx: &mut Context<Self>) -> Self {
        Self {
            tab: tab,
            focus_handle: cx.focus_handle()
        }
    }
}

impl Focusable for FilesPane {
    fn focus_handle(&self, cx: &gpui::App) -> FocusHandle {
        self.focus_handle.clone()
    }
}

impl Render for FilesPane {
    fn render(&mut self, window: &mut gpui::Window, cx: &mut gpui::Context<Self>) -> impl gpui::IntoElement {
        let items: Vec<QuickItem> = self.tab.read(cx).items.clone();
        div()
            .id("element-list")
            .flex()
            .flex_col()
            .flex_grow()
            .flex_basis(px(0.0))
            .overflow_y_scroll()
            .track_focus(&self.focus_handle(cx))
            .children(
                items.iter().map(
                    |item: &QuickItem| cx.new(|cx| Item::new(item.clone(), cx))
                ).collect::<Vec<Entity<Item>>>()
            )
    }
}
