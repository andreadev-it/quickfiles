use std::time::Duration;
use gpui::{Animation, AnimationExt, App, InteractiveElement, IntoElement, ParentElement, RenderOnce, StatefulInteractiveElement, Styled, Window, div, ease_out_quint, prelude::FluentBuilder, px};
use crate::colors;
use crate::components::{EventHandler, icon};
use crate::structs::{ShownToast, ToastId, ToastKind};

const TOAST_WIDTH: f32 = 260.0;
/// How far from the right the toasts start sliding in.
const SLIDE_DISTANCE: f32 = 40.0;
/// For both sliding in and sliding out.
pub const TOAST_SLIDE_DURATION: Duration = Duration::from_millis(200);

/// The toasts stacked in the bottom right corner of the element that holds
/// them, which must be `relative`. The newest is at the bottom.
#[derive(IntoElement)]
pub struct ToastList {
    toasts: Vec<ShownToast>,
    on_toast_dismissed: Option<EventHandler<ToastId>>,
}

impl ToastList {
    pub fn on_toast_dismissed(mut self, handler: impl Fn(ToastId, &mut Window, &mut App) + 'static) -> Self {
        self.on_toast_dismissed = Some(std::sync::Arc::new(handler));
        self
    }
}

impl RenderOnce for ToastList {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        div()
            .absolute()
            .right_2()
            .bottom_2()
            .flex()
            .flex_col()
            .items_end()
            .gap_2()
            .children(self.toasts.into_iter().map(|shown| render_toast(shown, self.on_toast_dismissed.clone())))
    }
}

fn render_toast(shown: ShownToast, on_dismissed: Option<EventHandler<ToastId>>) -> impl IntoElement {
    let ShownToast { id, toast, leaving } = shown;
    let (icon_name, icon_color) = match toast.kind {
        ToastKind::Info => ("info", colors::TEXT),
        ToastKind::Warning => ("warning", colors::WARNING),
        ToastKind::Error => ("x-circle", colors::ERROR),
    };
    let persistent = toast.persistent;
    let close_button = on_dismissed.clone().filter(|_| persistent).map(|handler| close_button(id, handler));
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
        .bg(colors::BACKGROUND)
        .border_1()
        .border_color(colors::BORDER_COLOR)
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
                .child(div().flex_1().min_w_0().child(toast.message))
                .children(close_button)
        )
        .when_some(toast.details, |el, details| {
            el.child(div().text_size(px(11.0)).text_color(colors::TEXT_MUTED).child(details))
        })
        .when_some(on_dismissed.filter(|_| !persistent), |el, handler| {
            el.on_click(move |_, window, cx| handler(id, window, cx))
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

fn close_button(id: ToastId, on_click: EventHandler<ToastId>) -> impl IntoElement {
    div()
        .id(("toast-close", id))
        .flex_none()
        .p_0p5()
        .rounded_sm()
        .cursor_pointer()
        .hover(|style| style.bg(colors::BACKGROUND_ALT))
        .child(icon("x").color(colors::TEXT_MUTED))
        .on_click(move |_, window, cx| on_click(id, window, cx))
}

pub fn toast_list(toasts: Vec<ShownToast>) -> ToastList {
    ToastList { toasts, on_toast_dismissed: None }
}
