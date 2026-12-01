//! A modal that asks to confirm an action, with Yes and No.

use gpui::{App, AppContext, Context, Div, EventEmitter, FocusHandle, Focusable, FontWeight, KeyDownEvent, ParentElement, Render, SharedString, Stateful, Styled, Window, div, prelude::*, px};
use crate::components::{AppRoot, ModalDismissed};
use crate::structs::{Theme, ThemeExtension};

const KEY_CONTEXT: &str = "ConfirmDialog";
const WIDTH: f32 = 420.0;

type ConfirmHandler = Box<dyn FnOnce(&mut Window, &mut App)>;

pub struct ConfirmDialog {
    title: SharedString,
    message: SharedString,
    /// Called only with Yes; No, Escape and a click outside do nothing
    on_confirm: Option<ConfirmHandler>,
    focus_handle: FocusHandle,
}

impl EventEmitter<ModalDismissed> for ConfirmDialog {}

impl ConfirmDialog {
    pub fn new(
        title: impl Into<SharedString>,
        message: impl Into<SharedString>,
        on_confirm: impl FnOnce(&mut Window, &mut App) + 'static,
        cx: &mut Context<Self>,
    ) -> Self {
        Self {
            title: title.into(),
            message: message.into(),
            on_confirm: Some(Box::new(on_confirm)),
            focus_handle: cx.focus_handle(),
        }
    }

    fn confirm(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(on_confirm) = self.on_confirm.take() {
            on_confirm(window, cx);
        }
        cx.emit(ModalDismissed);
    }

    fn key_down(&mut self, event: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        match event.keystroke.unparse(cx.platform_info().os).as_str() {
            "y" | "enter" => self.confirm(window, cx),
            "n" | "escape" => cx.emit(ModalDismissed),
            _ => return,
        }
        cx.stop_propagation();
    }
}

impl Focusable for ConfirmDialog {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus_handle.clone()
    }
}

impl Render for ConfirmDialog {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = *cx.theme();
        div()
            .track_focus(&self.focus_handle)
            .key_context(KEY_CONTEXT)
            .on_key_down(cx.listener(Self::key_down))
            .w(px(WIDTH))
            .flex()
            .flex_col()
            .gap_3()
            .p_3()
            .bg(theme.background)
            .border_1()
            .border_color(theme.border)
            .rounded_md()
            .shadow_lg()
            .child(div().font_weight(FontWeight::BOLD).child(self.title.clone()))
            .child(div().child(self.message.clone()))
            .child(
                div()
                    .flex()
                    .flex_row()
                    .justify_end()
                    .gap_2()
                    .child(
                        dialog_button("confirm-dialog-no", "[N]o", false, &theme)
                            .on_click(cx.listener(|_, _, _, cx| cx.emit(ModalDismissed)))
                    )
                    .child(
                        dialog_button("confirm-dialog-yes", "[Y]es", true, &theme)
                            .on_click(cx.listener(|this, _, window, cx| this.confirm(window, cx)))
                    )
            )
    }
}

/// The default button, chosen by Enter, is highlighted.
fn dialog_button(id: &'static str, label: &'static str, default: bool, theme: &Theme) -> Stateful<Div> {
    div()
        .id(id)
        .px_3()
        .py_1()
        .rounded_sm()
        .border_1()
        .border_color(theme.border)
        .cursor_pointer()
        .when(default, |el| el.bg(theme.selected_background))
        .when(!default, |el| el.hover(|el| el.bg(theme.hover_background)))
        .child(label)
}

/// Asks to confirm with a `ConfirmDialog` over the window, and calls
/// `on_confirm` only if the user chooses Yes.
pub fn show_confirm_dialog(
    title: impl Into<SharedString>,
    message: impl Into<SharedString>,
    on_confirm: impl FnOnce(&mut Window, &mut App) + 'static,
    window: &mut Window,
    cx: &mut App,
) {
    let dialog = cx.new(|cx| ConfirmDialog::new(title, message, on_confirm, cx));
    // Deferred, so that it works also while AppRoot itself is being updated
    window.defer(cx, move |window, cx| {
        let Some(Some(app_root)) = window.root::<AppRoot>() else {
            log::error!("The confirm dialog can't be shown: the window has no AppRoot");
            return;
        };
        app_root.update(cx, |app_root, cx| app_root.show_modal(dialog, window, cx));
    });
}
