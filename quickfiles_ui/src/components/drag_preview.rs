use gpui::{Context, FileDragPaths, IntoElement, ParentElement, Render, SharedString, Styled, Window, div};

use crate::colors;

/// What follows the cursor while items are dragged inside the window:
/// outside it, the system shows its own.
pub struct DragPreview {
    label: SharedString,
}

impl Render for DragPreview {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
            .px_2()
            .bg(colors::BACKGROUND_ALT)
            .rounded_sm()
            .border_1()
            .border_color(colors::BORDER_COLOR)
            .text_color(colors::TEXT)
            .whitespace_nowrap()
            .child(self.label.clone())
    }
}

/// The name of the dragged item, or how many they are.
pub fn drag_preview(paths: &FileDragPaths) -> DragPreview {
    let label = match paths.entries() {
        [(path, _)] => path.file_name().map(|name| name.to_string_lossy().into_owned()).unwrap_or_default(),
        entries => format!("{} items", entries.len()),
    };
    DragPreview { label: label.into() }
}
