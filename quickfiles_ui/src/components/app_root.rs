use gpui::{prelude::*, App, AppContext, Context, Entity, FocusHandle, Focusable, ParentElement, Render, Styled, Window, div, px};
use crate::{colors, components::{Sidebar, StatusBar, TabLayout, tab_list, toast_list}, structs::{AppState, StateExtension}};
use crate::features::toasts::{ToastExtension, toasts};
use crate::features::tabs::TabExtension;
use crate::features::transfer::{ItemsDropped, transfer_into};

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
        if let Some(toasts) = toasts(cx) {
            cx.observe(&toasts, |_, _, cx| cx.notify()).detach();
        }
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
        let sidebar_view = cx.new(Sidebar::new);
        let markers_panel = sidebar_view.read(cx).markers_panel().clone();
        cx.subscribe(&markers_panel, Self::on_items_dropped).detach();
        cx.subscribe(&tablayout_view, Self::on_items_dropped).detach();
        Self {
            sidebar_view,
            statusbar_view: cx.new(|cx| StatusBar::new(cur_folder_view, cx)),
            tablayout_view,
        }
    }
}

impl AppRoot {
    /// Puts the items in their destination, then reads the folders of the
    /// tab's panels again: the items may have left one of them and entered another.
    fn on_items_dropped<V>(&mut self, _: Entity<V>, evt: &ItemsDropped, cx: &mut Context<Self>) {
        let ItemsDropped { paths, destination, operation } = evt.clone();
        let tablayout = self.tablayout_view.downgrade();
        cx.spawn(async move |_, cx| {
            transfer_into(destination, paths, operation, cx).await;
            let _ = tablayout.update(cx, |tablayout, cx| tablayout.reload_panels(cx));
        }).detach();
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
                            .relative()
                            .border_t_1()
                            .border_color(colors::BORDER_COLOR)
                            .child(
                                tab_list("tablist", *state.curtab.read(cx), state.tabs.clone())
                                    .on_tab_clicked(|evt, _, app| {
                                        app.set_cur_tab(&evt.id);
                                    })
                            )
                            .child(self.tablayout_view.clone())
                            .child(
                                toast_list(toasts(cx).map(|toasts| toasts.read(cx).shown().to_vec()).unwrap_or_default())
                                    .on_toast_dismissed(|id, _, cx| cx.dismiss_toast(id))
                            )
                    )
            )
            .child(self.statusbar_view.clone())
    }
}
