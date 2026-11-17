use gpui::SharedString;

pub type ToastId = usize;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum ToastKind {
    Info,
    Warning,
    Error,
}

/// What a toast says, built with `Toast::info`, `Toast::warning` or `Toast::error` and shown
/// with `cx.toast(...)`.
#[derive(Clone)]
#[must_use = "a toast appears only when passed to cx.toast"]
pub struct Toast {
    pub kind: ToastKind,
    pub message: SharedString,
    /// A longer explanation, shown below the message
    pub details: Option<SharedString>,
    /// Stays until closed with its button, instead of going away by itself
    pub persistent: bool,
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
        Self { kind, message, details: None, persistent: false }
    }

    pub fn details(mut self, details: impl Into<SharedString>) -> Self {
        self.details = Some(details.into());
        self
    }

    pub fn persistent(mut self) -> Self {
        self.persistent = true;
        self
    }
}

#[derive(Clone)]
pub struct ShownToast {
    pub id: ToastId,
    pub toast: Toast,
    /// Sliding out, before being removed
    pub leaving: bool,
}

/// The toasts on screen, oldest first.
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
}
