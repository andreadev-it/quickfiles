use gpui::{prelude::*, Action, App, Div, FocusHandle, Focusable, MouseButton, Styled, div, px};
use crate::{colors, features::tabs::AddTab, structs::AppState};

pub struct TabList {
    focus_handle: FocusHandle
}

impl Focusable for TabList {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus_handle.clone()
    }
}

impl TabList {
    pub fn new(cx: &mut Context<Self>) -> Self {
        Self {
            focus_handle: cx.focus_handle()
        }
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
            .id("tablist")
            .track_focus(&self.focus_handle(cx))
            .flex()
            .gap(px(0.5))
            .flex_row()
            .items_center()
            .border_color(colors::BORDER_COLOR)
            .border_y_1()
            .children(
                app_state.tabs.iter().enumerate().map(|(tab_id, tab_entity)| {
                    let is_curtab = *curtab == tab_id;
                    
                    div()
                        .border_color(colors::BORDER_COLOR)
                        .border_r_1()
                        .bg(colors::BACKGROUND)
                        .px_2()
                        .h_full()
                        .flex()
                        .items_center()
                        .when(
                            is_curtab,
                            |d| d.bg(colors::BACKGROUND_ALT)
                        )
                        .when(
                            !is_curtab,
                            |d| d.cursor_pointer()
                                .hover(|d| d.bg(colors::BACKGROUND_ACTIVE))
                        )
                        .on_mouse_down(
                            MouseButton::Left,
                            cx.listener(
                                move |_, _e, _w, cx| Self::select_tab(tab_id, cx)
                            )
                        )
                        .child(tab_entity.read(cx).get_name(cx))
                }).collect::<Vec<Div>>()
            )
            .child(
                div()
                    .id("add-tab-btn")
                    .bg(colors::BACKGROUND_ALT)
                    .ml_2()
                    .my_1()
                    .rounded_full()
                    .h(px(18.0))
                    .w(px(18.0))
                    .line_height(px(0.0))
                    .flex()
                    .flex_row()
                    .items_center()
                    .justify_center()
                    .cursor_pointer()
                    .hover(|d| d.bg(colors::BACKGROUND_ACTIVE))
                    .on_mouse_down(
                        MouseButton::Left,
                        |_, win, cx| {
                            win.dispatch_action(AddTab.boxed_clone(), cx);
                        }
                    )
                    .child("+")
            )
    }
}
