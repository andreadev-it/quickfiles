use gpui::{prelude::*, App, AppContext, Context, Entity, FocusHandle, Focusable, ParentElement, Render, Styled, Window, div, px};
use crate::{colors, components::{Sidebar, StatusBar, TabLayout, tab_list}, structs::{AppState, StateExtension}};
use crate::features::tabs::TabExtension;

pub struct AppRoot {
    pub sidebar_view: Entity<Sidebar>,
    pub tablayout_view: Entity<TabLayout>,
    pub statusbar_view: Entity<StatusBar>,
}

// Focusing the app means focusing the current folder,
// since that's where the keyboard navigation lives.
impl Focusable for AppRoot {
    fn focus_handle(&self, cx: &App) -> FocusHandle {
        self.tablayout_view.read(cx).focus_handle(cx)
    }
}

impl AppRoot {
    pub fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let sidebar_visible = cx.state().sidebar_visible.clone();
        cx.observe(&sidebar_visible, |_, _, cx| cx.notify()).detach();
        // The list of tabs is not an entity: it changes through update_global
        cx.observe_global::<AppState>(|_, cx| cx.notify()).detach();
        // Coming back to the window keeps an ongoing rename or search focused
        cx.observe_window_activation(window, |this, window, cx| {
            let focus_handle = this.focus_handle(cx);
            if window.is_window_active() && !focus_handle.contains_focused(window, cx) {
                window.focus(&focus_handle, cx);
            }
        }).detach();

        let tablayout_view = cx.new(TabLayout::new);
        let cur_folder_view = tablayout_view.read(cx).cur_folder_view().clone();
        Self {
            sidebar_view: cx.new(Sidebar::new),
            statusbar_view: cx.new(|cx| StatusBar::new(cur_folder_view, cx)),
            tablayout_view,
        }
    }
}

impl Render for AppRoot {
    fn render(&mut self, _win: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let state = cx.state();
        
        div()
            .id("app")
            .flex()
            .flex_col()
            .w_full()
            .h_full()
            .bg(colors::BACKGROUND)
            .text_color(colors::TEXT)
            .text_size(px(12.0))
            .child(
                div()
                    .flex()
                    .flex_row()
                    .flex_grow_1()
                    .when(*state.sidebar_visible.read(cx), |el| el.child(self.sidebar_view.clone()))
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .flex_grow(1.0)
                            .border_t_1()
                            .border_color(colors::BORDER_COLOR)
                            .child(
                                tab_list("tablist", *state.curtab.read(cx), state.tabs.clone())
                                    .on_tab_clicked(|evt, _, app| {
                                        app.set_cur_tab(&evt.id);
                                    })
                            )
                            .child(self.tablayout_view.clone())
                    )
            )
            .child(self.statusbar_view.clone())
    }
}
