use std::path::Path;
use std::time::Duration;
use gpui::{App, AppContext, AsyncApp, Entity, Global, actions};
use crate::components::TOAST_SLIDE_DURATION;
use crate::structs::{Toast, ToastId, ToastKind, Toasts};

const INFO_DURATION: Duration = Duration::from_secs(3);
/// Longer, since warnings and errors usually need to be read in full.
const ERROR_DURATION: Duration = Duration::from_secs(6);

actions!(quickfiles, [ClearToasts]);

struct GlobalToasts(Entity<Toasts>);

impl Global for GlobalToasts {}

/// Before the rest of the app, which may report problems while starting.
pub fn init(cx: &mut App) {
    let toasts = cx.new(|_| Toasts::default());
    cx.set_global(GlobalToasts(toasts));
    cx.on_action(clear_toasts);
}

/// The toasts on screen; `None` before `init`.
pub fn toasts(cx: &App) -> Option<Entity<Toasts>> {
    cx.try_global::<GlobalToasts>().map(|global| global.0.clone())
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
            ToastKind::Warning | ToastKind::Error => Some(ERROR_DURATION),
        };
        // Before init there is nowhere to show it, but the log has it
        let Some(toasts) = toasts(self) else { return };
        let id = toasts.update(self, |toasts, cx| {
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
        let Some(toasts) = toasts(self) else { return };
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
    let Some(toasts) = toasts(cx) else { return };
    let ids: Vec<ToastId> = toasts.read(cx).shown().iter().map(|shown| shown.id).collect();
    for id in ids {
        cx.dismiss_toast(id);
    }
}

/// How many failed items a toast names, before "and N more".
const LISTED_FAILURES: usize = 3;

/// A single toast for the items an operation couldn't handle, given as their
/// name and error; `None` when none failed. `message` writes the sentence
/// around the name of the item, or around "3 of 5 items" when more failed.
pub fn failures_toast(failures: &[(String, String)], total: usize, message: impl FnOnce(&str) -> String) -> Option<Toast> {
    match failures {
        [] => None,
        [(name, error)] => Some(Toast::error(message(name)).details(error.clone())),
        _ => {
            let mut lines: Vec<String> = failures.iter()
                .take(LISTED_FAILURES)
                .map(|(name, error)| format!("{name}: {error}"))
                .collect();
            if failures.len() > LISTED_FAILURES {
                lines.push(format!("and {} more", failures.len() - LISTED_FAILURES));
            }
            let items = format!("{} of {total} items", failures.len());
            Some(Toast::error(message(&items)).details(lines.join("\n")))
        }
    }
}

/// The name of the item for a message, or the whole path for a root.
pub fn item_name(path: &Path) -> String {
    path.file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_else(|| path.display().to_string())
}
