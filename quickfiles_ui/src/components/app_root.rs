use gpui::{prelude::*, AnyView, App, AppContext, Context, Entity, EventEmitter, FocusHandle, Focusable, MouseButton, ParentElement, Render, Styled, Subscription, Window, div, hsla, px};
use crate::{components::{Sidebar, StatusBar, TabLayout, tab_list, toast_list}, structs::{AppState, StateExtension, ThemeExtension}};
use crate::features::file_picker::{OpenFilePicker, new_file_picker};
use crate::features::themes::{OpenThemePicker, new_theme_picker};
use crate::features::markers::{OpenMarkerPicker, new_marker_picker};
use crate::features::command_palette::{OpenCommandPalette, new_command_palette};
use crate::features::help::OpenHelp;
use crate::features::operations::ToggleOperations;
use crate::components::HelpDialog;
use crate::features::toasts::{ToastExtension, toasts};
use crate::features::tabs::TabExtension;
use crate::features::transfer::{ItemsDropped, transfer_into};
use crate::input::MODAL_CONTEXT;

pub struct AppRoot {
    pub sidebar_view: Entity<Sidebar>,
    pub tablayout_view: Entity<TabLayout>,
    pub statusbar_view: Entity<StatusBar>,
    /// Shown over the whole app, with the focus, until it is dismissed
    modal: Option<Modal>,
}

/// The modal is done, with its action chosen or not: whoever shows it closes it.
pub struct ModalDismissed;

struct Modal {
    view: AnyView,
    placement: ModalPlacement,
    focus_handle: FocusHandle,
    /// Focused again when the modal closes, like the search a dialog asked about
    previous_focus: Option<FocusHandle>,
    _dismissed: Subscription,
}

#[derive(Clone, Copy)]
enum ModalPlacement {
    /// Near the top: room below for modals that grow, like the pickers' results
    Top,
    Center,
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
            let focus_handle = match &this.modal {
                Some(modal) => modal.focus_handle.clone(),
                None => this.focus_handle(cx),
            };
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
            modal: None,
        }
    }

    /// Shows `view` over the app, focused, until it emits `ModalDismissed`;
    /// then the focus goes back where it was, or else to the current folder.
    /// It replaces the modal already shown, if any.
    pub fn show_modal<V>(&mut self, view: Entity<V>, window: &mut Window, cx: &mut Context<Self>)
    where
        V: Render + Focusable + EventEmitter<ModalDismissed>,
    {
        self.show_modal_at(view, ModalPlacement::Top, window, cx);
    }

    /// Like `show_modal`, but in the middle of the window.
    pub fn show_centered_modal<V>(&mut self, view: Entity<V>, window: &mut Window, cx: &mut Context<Self>)
    where
        V: Render + Focusable + EventEmitter<ModalDismissed>,
    {
        self.show_modal_at(view, ModalPlacement::Center, window, cx);
    }

    fn show_modal_at<V>(&mut self, view: Entity<V>, placement: ModalPlacement, window: &mut Window, cx: &mut Context<Self>)
    where
        V: Render + Focusable + EventEmitter<ModalDismissed>,
    {
        let focus_handle = view.focus_handle(cx);
        // A modal replaced keeps the focus it found
        let previous_focus = match self.modal.take() {
            Some(modal) => modal.previous_focus,
            None => window.focused(cx),
        };
        window.focus(&focus_handle, cx);
        self.modal = Some(Modal {
            previous_focus,
            _dismissed: cx.subscribe_in(&view, window, |this, _, _: &ModalDismissed, window, cx| this.close_modal(window, cx)),
            view: view.into(),
            placement,
            focus_handle,
        });
        cx.notify();
    }

    pub fn close_modal(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(modal) = self.modal.take() {
            let focus_handle = modal.previous_focus.unwrap_or_else(|| self.focus_handle(cx));
            window.focus(&focus_handle, cx);
            cx.notify();
        }
    }

    fn open_file_picker(&mut self, _: &OpenFilePicker, window: &mut Window, cx: &mut Context<Self>) {
        let picker = new_file_picker(cx.get_cur_tab(), window, cx);
        self.show_modal(picker, window, cx);
    }

    fn open_theme_picker(&mut self, _: &OpenThemePicker, window: &mut Window, cx: &mut Context<Self>) {
        let picker = new_theme_picker(window, cx);
        self.show_modal(picker, window, cx);
    }

    fn open_marker_picker(&mut self, _: &OpenMarkerPicker, window: &mut Window, cx: &mut Context<Self>) {
        let picker = new_marker_picker(window, cx);
        self.show_modal(picker, window, cx);
    }

    fn open_command_palette(&mut self, _: &OpenCommandPalette, window: &mut Window, cx: &mut Context<Self>) {
        let palette = new_command_palette(window, cx);
        self.show_modal(palette, window, cx);
    }

    fn open_help(&mut self, _: &OpenHelp, window: &mut Window, cx: &mut Context<Self>) {
        let help = cx.new(HelpDialog::new);
        self.show_centered_modal(help, window, cx);
    }

    fn toggle_operations(&mut self, _: &ToggleOperations, window: &mut Window, cx: &mut Context<Self>) {
        self.statusbar_view.update(cx, |statusbar, cx| statusbar.toggle_operations(window, cx));
    }

    /// The modal over a backdrop that dismisses it when clicked.
    fn render_modal(modal: &Modal, cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .absolute()
            .top_0()
            .left_0()
            .size_full()
            .child(
                div()
                    .id("modal-backdrop")
                    .absolute()
                    .top_0()
                    .left_0()
                    .size_full()
                    .bg(hsla(0.0, 0.0, 0.0, 0.35))
                    .occlude()
                    .on_mouse_down(MouseButton::Left, cx.listener(|this, _, window, cx| this.close_modal(window, cx)))
            )
            .child(
                div()
                    .absolute()
                    .left_0()
                    .w_full()
                    .flex()
                    .justify_center()
                    .map(|el| match modal.placement {
                        ModalPlacement::Top => el.top(px(60.0)),
                        ModalPlacement::Center => el.top_0().h_full().items_center(),
                    })
                    // Clicks on the modal don't reach the backdrop
                    .child(div().occlude().key_context(MODAL_CONTEXT).child(modal.view.clone()))
            )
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
        let theme = *cx.theme();
        let state = cx.state();
        
        div()
            .id("app")
            .on_action(cx.listener(Self::open_file_picker))
            .on_action(cx.listener(Self::open_theme_picker))
            .on_action(cx.listener(Self::open_marker_picker))
            .on_action(cx.listener(Self::open_command_palette))
            .on_action(cx.listener(Self::open_help))
            .on_action(cx.listener(Self::toggle_operations))
            .relative()
            .flex()
            .flex_col()
            .w_full()
            .h_full()
            .bg(theme.background)
            .text_color(theme.text)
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
                            .border_color(theme.border)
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
            .when_some(self.modal.as_ref(), |el, modal| el.child(Self::render_modal(modal, cx)))
    }
}
