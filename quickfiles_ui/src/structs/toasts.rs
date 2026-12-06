use gpui::{App, Context, SharedString, Window};
use crate::components::TOAST_SLIDE_DURATION;

pub type ToastId = usize;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum ToastKind {
    Info,
    Warning,
    Error,
}

/// What a toast says, built with `Toast::info`, `Toast::warning` or `Toast::error` and shown
/// with `cx.toast(...)`.
#[must_use = "a toast appears only when passed to cx.toast"]
pub struct Toast {
    pub kind: ToastKind,
    pub message: SharedString,
    /// A longer explanation, shown below the message
    pub details: Option<SharedString>,
    /// Stays until closed with its button, instead of going away by itself
    pub persistent: bool,
    pub action: Option<ToastAction>,
}

/// A button on the toast, which runs `handler` once and closes the toast.
pub struct ToastAction {
    pub label: SharedString,
    /// Taken when the button is clicked
    handler: Option<Box<dyn FnOnce(&mut Window, &mut App)>>,
}

impl Toast {
    pub fn info(message: impl Into<SharedString>) -> Self {
        Self::new(ToastKind::Info, message.into())
    }

    pub fn warning(message: impl Into<SharedString>) -> Self {
        Self::new(ToastKind::Warning, message.into())
    }

    pub fn error(message: impl Into<SharedString>) -> Self {
        Self::new(ToastKind::Error, message.into())
    }

    fn new(kind: ToastKind, message: SharedString) -> Self {
        Self { kind, message, details: None, persistent: false, action: None }
    }

    pub fn details(mut self, details: impl Into<SharedString>) -> Self {
        self.details = Some(details.into());
        self
    }

    pub fn persistent(mut self) -> Self {
        self.persistent = true;
        self
    }

    /// A button labeled `label` that runs `handler` and closes the toast.
    /// The toast should be persistent too, or it may go away before the user reaches the button.
    pub fn action(mut self, label: impl Into<SharedString>, handler: impl FnOnce(&mut Window, &mut App) + 'static) -> Self {
        self.action = Some(ToastAction { label: label.into(), handler: Some(Box::new(handler)) });
        self
    }
}

pub struct ShownToast {
    pub id: ToastId,
    pub toast: Toast,
    /// Sliding out, before being removed
    pub leaving: bool,
}

/// The toasts on screen, oldest first. It is also the view that shows them,
/// in `components::toast_list`.
#[derive(Default)]
pub struct Toasts {
    shown: Vec<ShownToast>,
    next_id: ToastId,
}

impl Toasts {
    pub fn shown(&self) -> &[ShownToast] {
        &self.shown
    }

    pub fn add(&mut self, toast: Toast) -> ToastId {
        let id = self.next_id;
        self.next_id += 1;
        self.shown.push(ShownToast { id, toast, leaving: false });
        id
    }

    /// Whether the toast started leaving now: not when it's already leaving or gone.
    pub fn start_leaving(&mut self, id: ToastId) -> bool {
        match self.shown.iter_mut().find(|shown| shown.id == id && !shown.leaving) {
            Some(shown) => {
                shown.leaving = true;
                true
            }
            None => false,
        }
    }

    /// Does nothing when the toast is already gone.
    pub fn remove(&mut self, id: ToastId) {
        self.shown.retain(|shown| shown.id != id);
    }

    /// The toast slides out first, then leaves the list.
    pub fn dismiss(&mut self, id: ToastId, cx: &mut Context<Self>) {
        if !self.start_leaving(id) {
            return;
        }
        cx.notify();
        cx.spawn(async move |this, cx| {
            cx.background_executor().timer(TOAST_SLIDE_DURATION).await;
            this.update(cx, |this, cx| {
                this.remove(id);
                cx.notify();
            }).ok();
        })
        .detach();
    }

    /// Runs the action of the toast, once, and closes it.
    pub fn run_action(&mut self, id: ToastId, window: &mut Window, cx: &mut Context<Self>) {
        let handler = self.shown.iter_mut()
            .find(|shown| shown.id == id && !shown.leaving)
            .and_then(|shown| shown.toast.action.as_mut())
            .and_then(|action| action.handler.take());
        let Some(handler) = handler else { return };
        self.dismiss(id, cx);
        // After this update: the handler may show a toast in turn, which updates the toasts
        window.defer(cx, handler);
    }
}
