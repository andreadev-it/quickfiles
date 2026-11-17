use std::time::Duration;
use gpui::{App, SharedString};
use crate::structs::{StateExtension, ToastId, ToastKind};

const INFO_DURATION: Duration = Duration::from_secs(4);
/// Longer, since an error usually needs to be read in full.
const ERROR_DURATION: Duration = Duration::from_secs(8);

/// Shows short messages to the user from any context. They go away by
/// themselves after a while, or when clicked.
pub trait ToastExtension {
    fn toast_info(&mut self, message: impl Into<SharedString>, details: Option<SharedString>);
    fn toast_error(&mut self, message: impl Into<SharedString>, details: Option<SharedString>);
    fn dismiss_toast(&mut self, id: ToastId);
}

impl ToastExtension for App {
    fn toast_info(&mut self, message: impl Into<SharedString>, details: Option<SharedString>) {
        show_toast(ToastKind::Info, message.into(), details, INFO_DURATION, self);
    }

    fn toast_error(&mut self, message: impl Into<SharedString>, details: Option<SharedString>) {
        show_toast(ToastKind::Error, message.into(), details, ERROR_DURATION, self);
    }

    fn dismiss_toast(&mut self, id: ToastId) {
        self.state().toasts.clone().update(self, |toasts, cx| {
            toasts.remove(id);
            cx.notify();
        });
    }
}

fn show_toast(kind: ToastKind, message: SharedString, details: Option<SharedString>, duration: Duration, cx: &mut App) {
    let id = cx.state().toasts.clone().update(cx, |toasts, cx| {
        cx.notify();
        toasts.add(kind, message, details)
    });
    cx.spawn(async move |cx| {
        cx.background_executor().timer(duration).await;
        cx.update(|cx| cx.dismiss_toast(id));
    })
    .detach();
}
