use std::time::Duration;
use gpui::{Animation, AnimationExt, App, InteractiveElement, IntoElement, ParentElement, RenderOnce, StatefulInteractiveElement, Styled, Window, div, ease_out_quint, prelude::FluentBuilder, px};
use crate::colors;
use crate::components::{EventHandler, icon};
use crate::structs::{Toast, ToastId, ToastKind};

const TOAST_WIDTH: f32 = 320.0;
/// How far from the right the toasts start sliding in.
const SLIDE_DISTANCE: f32 = 40.0;
const SLIDE_DURATION: Duration = Duration::from_millis(200);

/// The toasts stacked in the bottom right corner of the element that holds
/// them, which must be `relative`. The newest is at the bottom.
#[derive(IntoElement)]
pub struct ToastList {
    toasts: Vec<Toast>,
    on_toast_clicked: Option<EventHandler<ToastId>>,
}

impl ToastList {
    pub fn on_toast_clicked(mut self, handler: impl Fn(ToastId, &mut Window, &mut App) + 'static) -> Self {
        self.on_toast_clicked = Some(std::sync::Arc::new(handler));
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
            .children(self.toasts.into_iter().map(|toast| render_toast(toast, self.on_toast_clicked.clone())))
    }
}

fn render_toast(toast: Toast, on_click: Option<EventHandler<ToastId>>) -> impl IntoElement {
    let (icon_name, icon_color) = match toast.kind {
        ToastKind::Info => ("info", colors::TEXT),
        ToastKind::Error => ("x-circle", colors::ERROR),
    };
    let id = toast.id;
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
        )
        .when_some(toast.details, |el, details| {
            el.child(div().text_size(px(11.0)).text_color(colors::TEXT_MUTED).child(details))
        })
        .when_some(on_click, |el, handler| el.on_click(move |_, window, cx| handler(id, window, cx)))
        .with_animation(
            ("toast-in", id),
            Animation::new(SLIDE_DURATION).with_easing(ease_out_quint()),
            |el, delta| el.left(px(SLIDE_DISTANCE * (1.0 - delta))).opacity(delta),
        )
}

pub fn toast_list(toasts: Vec<Toast>) -> ToastList {
    ToastList { toasts, on_toast_clicked: None }
}
