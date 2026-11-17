use gpui::SharedString;

pub type ToastId = usize;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum ToastKind {
    Info,
    Error,
}

#[derive(Clone)]
pub struct Toast {
    pub id: ToastId,
    pub kind: ToastKind,
    pub message: SharedString,
    /// A longer explanation, shown below the message
    pub details: Option<SharedString>,
}

/// The toasts on screen, oldest first.
#[derive(Default)]
pub struct Toasts {
    shown: Vec<Toast>,
    next_id: ToastId,
}

impl Toasts {
    pub fn shown(&self) -> &[Toast] {
        &self.shown
    }

    pub fn add(&mut self, kind: ToastKind, message: SharedString, details: Option<SharedString>) -> ToastId {
        let id = self.next_id;
        self.next_id += 1;
        self.shown.push(Toast { id, kind, message, details });
        id
    }

    /// Does nothing when the toast is already gone.
    pub fn remove(&mut self, id: ToastId) {
        self.shown.retain(|toast| toast.id != id);
    }
}
