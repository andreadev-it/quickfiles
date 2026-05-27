use std::env::home_dir;

use gpui::{Action, App, AppContext, Context, Entity, FocusHandle, Focusable, ParentElement, Render, Styled, Window, div, prelude::*, px};
use crate::{colors, components::{Sidebar, TabLayout, TabList}, structs::AppState};
use crate::features::tabs::{add_tab, next_tab, prev_tab, close_tab};

pub struct AppRoot {
    pub tablist_view: Entity<TabList>,
    pub sidebar_view: Entity<Sidebar>,
    pub tablayout_view: Entity<TabLayout>,
    focus_handle: FocusHandle
}

impl Focusable for AppRoot {
    fn focus_handle(&self, cx: &App) -> FocusHandle {
        self.focus_handle.clone()
    }
}

impl AppRoot {
    pub fn new(cx: &mut Context<Self>) -> Self {
        Self {
            tablist_view: cx.new(|cx| TabList::new(cx)),
            sidebar_view: cx.new(|_| Sidebar::new()),
            tablayout_view: cx.new(|cx| TabLayout::new(cx)),
            focus_handle: cx.focus_handle()
        }
    }
}

impl Render for AppRoot {
    fn render(&mut self, _win: &mut gpui::Window, cx: &mut gpui::Context<Self>) -> impl gpui::IntoElement {
        div()
            .id("app")
            .track_focus(&self.focus_handle(cx))
            .on_action(cx.listener(add_tab))
            .on_action(cx.listener(next_tab))
            .on_action(cx.listener(prev_tab))
            .on_action(cx.listener(close_tab))
            .flex()
            .flex_row()
            .bg(colors::BACKGROUND)
            .text_color(colors::TEXT)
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
