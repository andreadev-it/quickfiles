use std::time::Duration;
use gpui::{App, AsyncApp, actions};
use crate::components::TOAST_SLIDE_DURATION;
use crate::structs::{StateExtension, Toast, ToastId, ToastKind};

const INFO_DURATION: Duration = Duration::from_secs(3);
/// Longer, since an error usually needs to be read in full.
const ERROR_DURATION: Duration = Duration::from_secs(6);

actions!(quickfiles, [ClearToasts]);

pub fn init(cx: &mut App) {
    cx.on_action(clear_toasts);
}

/// Shows short messages to the user from any context. They go away by
/// themselves after a while, or when clicked; the persistent ones only with
/// their close button.
pub trait ToastExtension {
    fn toast(&mut self, toast: Toast);
    fn dismiss_toast(&mut self, id: ToastId);
}

impl ToastExtension for App {
    fn toast(&mut self, toast: Toast) {
        let duration = match toast.kind {
            _ if toast.persistent => None,
            ToastKind::Info => Some(INFO_DURATION),
            ToastKind::Error => Some(ERROR_DURATION),
        };
        let id = self.state().toasts.clone().update(self, |toasts, cx| {
            cx.notify();
            toasts.add(toast)
        });
        let Some(duration) = duration else { return };
        self.spawn(async move |cx| {
            cx.background_executor().timer(duration).await;
            cx.dismiss_toast(id);
        })
        .detach();
    }

    /// The toast slides out first, then leaves the list.
    fn dismiss_toast(&mut self, id: ToastId) {
        let toasts = self.state().toasts.clone();
        let started = toasts.update(self, |toasts, cx| {
            cx.notify();
            toasts.start_leaving(id)
        });
        if !started {
            return;
        }
        self.spawn(async move |cx| {
            cx.background_executor().timer(TOAST_SLIDE_DURATION).await;
            toasts.update(cx, |toasts, cx| {
                toasts.remove(id);
                cx.notify();
            });
        })
        .detach();
    }
}

/// For the async code, which can reach the app only inside `update`.
impl ToastExtension for AsyncApp {
    fn toast(&mut self, toast: Toast) {
        self.update(|cx| cx.toast(toast));
    }

    fn dismiss_toast(&mut self, id: ToastId) {
        self.update(|cx| cx.dismiss_toast(id));
    }
}

/// Closes all the toasts, the persistent ones too.
fn clear_toasts(_: &ClearToasts, cx: &mut App) {
    let ids: Vec<ToastId> = cx.state().toasts.read(cx).shown().iter().map(|shown| shown.id).collect();
    for id in ids {
        cx.dismiss_toast(id);
    }
}
