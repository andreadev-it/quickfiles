use std::env::home_dir;

use gpui::{App, AppContext, Div, Entity, FocusHandle, Focusable, MouseButton, Styled, div, prelude::*, px};
use crate::{colors, structs::AppState};

pub struct TabList {
    focus_handle: FocusHandle
}

impl Focusable for TabList {
    fn focus_handle(&self, cx: &App) -> FocusHandle {
        self.focus_handle.clone()
    }
}

impl TabList {
    pub fn new(cx: &mut Context<Self>) -> Self {
        Self {
            focus_handle: cx.focus_handle()
        }
    }
    
    pub fn add_tab(&self, cx: &mut Context<Self>) {
        println!("Adding tab (event)");
        cx.update_global::<AppState, ()>(|state, cx| {
            println!("Adding tab...");
            let path = home_dir().unwrap();
            state.add_tab(path, cx);
            println!("Tab added. Now tabs are: {:?}", state.tabs);
        });
    }
    
    pub fn select_tab(tab_id: usize, cx: &mut Context<Self>) {
        cx.update_global::<AppState, ()>(|state, cx| {
            println!("Selecting tab {}", tab_id);
            state.curtab.update(cx, |id, cx| {
                id.clone_from(&tab_id);
                cx.notify();
            })
        })
    }
}

impl Render for TabList {
    fn render(&mut self, _window: &mut gpui::Window, cx: &mut Context<Self>) -> impl IntoElement {
        let app_state = cx.global::<AppState>();
        let curtab = app_state.curtab.read(cx);
        div()
            .flex()
            .flex_row()
            .items_center()
            .gap_1()
            .px_1()
            .children(
                app_state.tabs.iter().map(|tab_entity| {
                    let tab_id = tab_entity.read(cx).id;
                    
                    div()
                        .border_color(colors::BORDER_COLOR)
                        .border_1()
                        .rounded_sm()
                        .bg(colors::BACKGROUND_ALT)
                        .px_2()
                        .when(
                            *curtab == tab_id,
                            |d| d.border_b_0()
                                .rounded_b(px(0.0))
                        )
                        .on_mouse_down(
                            MouseButton::Left,
                            cx.listener(
                                move |el, _e, _w, cx| Self::select_tab(tab_id, cx)
                            )
                        )
                        .child(tab_entity.read(cx).get_name(cx))
                }).collect::<Vec<Div>>()
            )
            .child(
                div()
                    .id("add-tab-btn")
                    .bg(colors::BACKGROUND_ALT)
                    .rounded_full()
                    .h(px(18.0))
                    .w(px(18.0))
                    .line_height(px(0.0))
                    .flex()
                    .flex_row()
                    .items_center()
                    .justify_center()
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(
                            |el, _event, _win, cx| Self::add_tab(el, cx)
                        )
                    )
                    .child("+")
            )
    }
}

pub fn tablist() {
    return 
}
