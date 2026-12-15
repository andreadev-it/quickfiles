use gpui::{AnyView, App, AppContext, Context, Entity, EventEmitter, FocusHandle, Focusable, KeyContext, MouseButton, ParentElement, Pixels, Point, Render, Styled, Subscription, Window, anchored, div, hsla, prelude::*, px};
use crate::{components::{Sidebar, StatusBar, TabLayout, tab_list}, structs::{AppState, StateExtension, ThemeExtension}};
use crate::features::file_picker::{OpenFilePicker, new_file_picker};
use crate::features::folder_picker::{OpenFolderPicker, new_folder_picker};
use crate::features::themes::{OpenThemePicker, new_theme_picker};
use crate::features::markers::{OpenMarkerPicker, new_marker_picker};
use crate::features::command_palette::{OpenCommandPalette, new_command_palette};
use crate::features::help::OpenHelp;
use crate::features::operations::ToggleOperations;
use crate::features::focus::{FocusLeft, FocusRight};
use crate::features::sidebar::ToggleSidebar;
use crate::components::HelpDialog;
use crate::features::toasts::toasts;
use crate::features::tabs::TabExtension;
use crate::features::transfer::{ItemsDropped, transfer_into};
use crate::input::{BOUNDARY_CONTEXT, MODAL_CONTEXT};

pub struct AppRoot {
    pub sidebar_view: Entity<Sidebar>,
    pub tablayout_view: Entity<TabLayout>,
    pub statusbar_view: Entity<StatusBar>,
    /// Shown over the whole app, with the focus, until it is dismissed
    modal: Option<Modal>,
    /// The panel that had the focus last: it gets it back when the window does
    focused_panel: Panel,
    _focus_subscriptions: [Subscription; 2],
}

/// The panels side by side that take the focus, from left to right.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Panel {
    Sidebar,
    CurrentFolder,
}

const PANELS: [Panel; 2] = [Panel::Sidebar, Panel::CurrentFolder];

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
    /// At a point of the window, like a menu where the click was; the app
    /// stays visible behind it
    At(Point<Pixels>),
}

// Focusing the app means focusing the panel that had the focus last: the
// current folder, unless the user moved to another one.
impl Focusable for AppRoot {
    fn focus_handle(&self, cx: &App) -> FocusHandle {
        let panel = if self.is_shown(self.focused_panel, cx) { self.focused_panel } else { Panel::CurrentFolder };
        self.panel_focus_handle(panel, cx)
    }
}

impl AppRoot {
    pub fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let sidebar_visible = cx.state().sidebar_visible.clone();
        // Hidden by the configuration, not only by ToggleSidebar: the focus can't stay in it
        cx.observe_in(&sidebar_visible, window, |this, visible, window, cx| {
            if !*visible.read(cx) && this.panel_focus_handle(Panel::Sidebar, cx).contains_focused(window, cx) {
                this.focus_panel(Panel::CurrentFolder, window, cx);
            }
            cx.notify();
        }).detach();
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
        cx.subscribe(&sidebar_view, Self::on_items_dropped).detach();
        cx.subscribe(&tablayout_view, Self::on_items_dropped).detach();
        let sidebar_focus = sidebar_view.read(cx).focus_handle(cx);
        let folder_focus = tablayout_view.read(cx).focus_handle(cx);
        let _focus_subscriptions = [
            cx.on_focus_in(&sidebar_focus, window, |this, _, _| this.focused_panel = Panel::Sidebar),
            cx.on_focus_in(&folder_focus, window, |this, _, _| this.focused_panel = Panel::CurrentFolder),
        ];
        Self {
            sidebar_view,
            statusbar_view: cx.new(|cx| StatusBar::new(cur_folder_view, cx)),
            tablayout_view,
            modal: None,
            focused_panel: Panel::CurrentFolder,
            _focus_subscriptions,
        }
    }

    fn panel_focus_handle(&self, panel: Panel, cx: &App) -> FocusHandle {
        match panel {
            Panel::Sidebar => self.sidebar_view.read(cx).focus_handle(cx),
            Panel::CurrentFolder => self.tablayout_view.read(cx).focus_handle(cx),
        }
    }

    fn is_shown(&self, panel: Panel, cx: &App) -> bool {
        match panel {
            Panel::Sidebar => *cx.state().sidebar_visible.read(cx),
            Panel::CurrentFolder => true,
        }
    }

    fn focus_panel(&mut self, panel: Panel, window: &mut Window, cx: &mut Context<Self>) {
        self.focused_panel = panel;
        window.focus(&self.panel_focus_handle(panel, cx), cx);
    }

    /// Focuses the panel shown `offset` places from the focused one, if there is one.
    fn focus_by_offset(&mut self, offset: isize, window: &mut Window, cx: &mut Context<Self>) {
        let shown: Vec<Panel> = PANELS.into_iter().filter(|panel| self.is_shown(*panel, cx)).collect();
        let focused = shown.iter()
            .position(|panel| self.panel_focus_handle(*panel, cx).contains_focused(window, cx))
            .or_else(|| shown.iter().position(|panel| *panel == self.focused_panel));
        let Some(focused) = focused else { return };
        if let Some(target) = focused.checked_add_signed(offset).and_then(|index| shown.get(index)) {
            self.focus_panel(*target, window, cx);
        }
    }

    fn focus_left(&mut self, _: &FocusLeft, window: &mut Window, cx: &mut Context<Self>) {
        self.focus_by_offset(-1, window, cx);
    }

    fn focus_right(&mut self, _: &FocusRight, window: &mut Window, cx: &mut Context<Self>) {
        self.focus_by_offset(1, window, cx);
    }

    /// The sidebar shown takes the focus; when hidden, it gives the focus
    /// back to the folder if it had it.
    fn toggle_sidebar(&mut self, _: &ToggleSidebar, window: &mut Window, cx: &mut Context<Self>) {
        let had_focus = self.panel_focus_handle(Panel::Sidebar, cx).contains_focused(window, cx);
        cx.update_state(|state, cx| state.toggle_sidebar(cx));
        if self.is_shown(Panel::Sidebar, cx) {
            self.focus_panel(Panel::Sidebar, window, cx);
        } else if had_focus {
            self.focus_panel(Panel::CurrentFolder, window, cx);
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

    pub fn has_modal(&self) -> bool {
        self.modal.is_some()
    }

    /// Like `show_modal`, but at `position`, without darkening the app.
    pub fn show_context_menu<V>(&mut self, view: Entity<V>, position: Point<Pixels>, window: &mut Window, cx: &mut Context<Self>)
    where
        V: Render + Focusable + EventEmitter<ModalDismissed>,
    {
        self.show_modal_at(view, ModalPlacement::At(position), window, cx);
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

    fn open_folder_picker(&mut self, _: &OpenFolderPicker, window: &mut Window, cx: &mut Context<Self>) {
        let picker = new_folder_picker(window, cx);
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

    /// The modal over a backdrop that dismisses it when clicked, with either button.
    fn render_modal(modal: &Modal, cx: &mut Context<Self>) -> impl IntoElement {
        // A boundary: its keys run no action of the app behind it
        let mut key_context = KeyContext::default();
        key_context.add(MODAL_CONTEXT);
        key_context.add(BOUNDARY_CONTEXT);
        // Clicks on the modal don't reach the backdrop
        let content = div().occlude().key_context(key_context).child(modal.view.clone());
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
                    .when(!matches!(modal.placement, ModalPlacement::At(_)), |el| el.bg(hsla(0.0, 0.0, 0.0, 0.35)))
                    .occlude()
                    .on_mouse_down(MouseButton::Left, cx.listener(|this, _, window, cx| this.close_modal(window, cx)))
                    .on_mouse_down(MouseButton::Right, cx.listener(|this, _, window, cx| this.close_modal(window, cx)))
            )
            .map(|el| match modal.placement {
                // Moved inside the window when it would go past its edges
                ModalPlacement::At(position) => el.child(anchored().position(position).snap_to_window_with_margin(px(4.0)).child(content)),
                placement => el.child(
                    div()
                        .absolute()
                        .left_0()
                        .w_full()
                        .flex()
                        .justify_center()
                        .map(|el| match placement {
                            ModalPlacement::Center => el.top_0().h_full().items_center(),
                            _ => el.top(px(60.0)),
                        })
                        .child(content)
                ),
            })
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
            .on_action(cx.listener(Self::open_folder_picker))
            .on_action(cx.listener(Self::open_theme_picker))
            .on_action(cx.listener(Self::open_marker_picker))
            .on_action(cx.listener(Self::open_command_palette))
            .on_action(cx.listener(Self::open_help))
            .on_action(cx.listener(Self::toggle_operations))
            .on_action(cx.listener(Self::focus_left))
            .on_action(cx.listener(Self::focus_right))
            .on_action(cx.listener(Self::toggle_sidebar))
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
                    // Without it the row is as tall as the sidebar's content, and the app overflows
                    .min_h_0()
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
                            .children(toasts(cx))
                    )
            )
            .child(self.statusbar_view.clone())
            .when_some(self.modal.as_ref(), |el, modal| el.child(Self::render_modal(modal, cx)))
    }
}
