use gpui::{prelude::*, App, AppContext, Context, Entity, FocusHandle, Focusable, ParentElement, Render, Styled, Window, div, px};
use crate::{colors, components::{Sidebar, TabLayout, tab_list}, structs::AppState};
use crate::features::tabs::{TabExtension, add_tab, next_tab, prev_tab, close_tab};

pub struct AppRoot {
    pub sidebar_view: Entity<Sidebar>,
    pub tablayout_view: Entity<TabLayout>,
}

// Focusing the app means focusing the current folder,
// since that's where the keyboard navigation lives.
impl Focusable for AppRoot {
    fn focus_handle(&self, cx: &App) -> FocusHandle {
        self.tablayout_view.read(cx).focus_handle(cx)
    }
}

impl AppRoot {
    pub fn new(cx: &mut Context<Self>) -> Self {
        Self {
            sidebar_view: cx.new(|_| Sidebar::new()),
            tablayout_view: cx.new(|cx| TabLayout::new(cx)),
        }
    }
}

impl Render for AppRoot {
    fn render(&mut self, _win: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let state = cx.global::<AppState>();
        
        div()
            .id("app")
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
                    .flex()
                    .flex_col()
                    .flex_grow(1.0)
                    .child(
                        tab_list("tablist", state.curtab.read(cx).clone(), state.tabs.clone())
                            .on_tab_clicked(|evt, _, app| {
                                app.set_cur_tab(&evt.id);
                            })
                    )
                    .child(self.tablayout_view.clone())
            )
    }
}
