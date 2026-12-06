use std::time::Duration;
use gpui::{Animation, AnimationExt, Context, InteractiveElement, IntoElement, ParentElement, Render, StatefulInteractiveElement, Styled, Window, div, ease_out_quint, prelude::FluentBuilder, px};
use crate::components::{ButtonVariant, button, icon};
use crate::structs::{ShownToast, Theme, ThemeExtension, ToastId, ToastKind, Toasts};

const TOAST_WIDTH: f32 = 260.0;
/// How far from the right the toasts start sliding in.
const SLIDE_DISTANCE: f32 = 40.0;
/// For both sliding in and sliding out.
pub const TOAST_SLIDE_DURATION: Duration = Duration::from_millis(200);

/// The toasts stacked in the bottom right corner of the element that holds
/// them, which must be `relative`. The newest is at the bottom.
impl Render for Toasts {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = *cx.theme();
        div()
            .absolute()
            .right_2()
            .bottom_2()
            .flex()
            .flex_col()
            .items_end()
            .gap_2()
            .children(self.shown().iter().map(|shown| render_toast(shown, &theme, cx)))
    }
}

fn render_toast(shown: &ShownToast, theme: &Theme, cx: &mut Context<Toasts>) -> impl IntoElement + use<> {
    let ShownToast { id, toast, leaving } = shown;
    let (id, leaving) = (*id, *leaving);
    let (icon_name, icon_color) = match toast.kind {
        ToastKind::Info => ("info", theme.text),
        ToastKind::Warning => ("warning", theme.warning),
        ToastKind::Error => ("x-circle", theme.error),
    };
    let persistent = toast.persistent;
    let close_button = if persistent { Some(close_button(id, theme, cx)) } else { None };
    let action_button = toast.action.as_ref().map(|action| {
        button(("toast-action", id))
            .label(action.label.clone())
            .variant(ButtonVariant::Outlined)
            .on_click(cx.listener(move |toasts, _, window, cx| {
                // Not a click on the toast, which would close it without the action
                cx.stop_propagation();
                toasts.run_action(id, window, cx);
            }))
    });
    // A new id starts the animation again
    let animation_id = if leaving { ("toast-out", id) } else { ("toast-in", id) };
    div()
        .id(("toast", id))
        .relative()
        .w(px(TOAST_WIDTH))
        .flex()
        .flex_col()
        .gap_1()
        .p_2()
        .bg(theme.background)
        .border_1()
        .border_color(theme.border)
        .rounded_md()
        // The rows below don't get the clicks or the hover
        .occlude()
        .child(
            div()
                .flex()
                .flex_row()
                .items_center()
                .gap_2()
                .child(icon(icon_name).color(icon_color))
                .child(div().flex_1().min_w_0().child(toast.message.clone()))
                .children(close_button)
        )
        .when_some(toast.details.clone(), |el, details| {
            el.child(div().text_size(px(11.0)).text_color(theme.text_muted).child(details))
        })
        .when_some(action_button, |el, action_button| {
            el.child(div().flex().flex_row().justify_end().pt_1().child(action_button))
        })
        .when(!persistent, |el| {
            el.on_click(cx.listener(move |toasts, _, _, cx| toasts.dismiss(id, cx)))
        })
        .with_animation(
            animation_id,
            Animation::new(TOAST_SLIDE_DURATION).with_easing(ease_out_quint()),
            move |el, delta| {
                let shown = if leaving { 1.0 - delta } else { delta };
                el.left(px(SLIDE_DISTANCE * (1.0 - shown))).opacity(shown)
            },
        )
}

fn close_button(id: ToastId, theme: &Theme, cx: &mut Context<Toasts>) -> impl IntoElement + use<> {
    button(("toast-close", id))
        .icon("x")
        .icon_color(theme.text_muted)
        .on_click(cx.listener(move |toasts, _, _, cx| toasts.dismiss(id, cx)))
}
