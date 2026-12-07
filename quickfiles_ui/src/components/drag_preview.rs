use gpui::{Context, FileDragPaths, IntoElement, ParentElement, Pixels, Point, Render, SharedString, Styled, Window, div, px};

use crate::structs::ThemeExtension;

/// What follows the cursor while items are dragged inside the window:
/// outside it, the system shows its own.
pub struct DragPreview {
    label: SharedString,
    /// Where the row was grabbed: GPUI draws the preview that far from the
    /// cursor, as if it were the whole row.
    cursor_offset: Point<Pixels>,
}

/// Puts the label just past the cursor.
const CURSOR_GAP: Pixels = px(12.0);

impl Render for DragPreview {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = *cx.theme();
        div()
            .pl(self.cursor_offset.x + CURSOR_GAP)
            .pt(self.cursor_offset.y + CURSOR_GAP)
            .child(
                div()
                    .px_2()
                    .max_w(px(100.0))
                    .text_ellipsis()
                    .bg(theme.panel_background)
                    .rounded_sm()
                    .border_1()
                    .border_color(theme.border)
                    .text_color(theme.text)
                    .text_size(px(12.0))
                    .whitespace_nowrap()
                    .child(self.label.clone())
            )
    }
}

impl DragPreview {
    pub fn new(label: impl Into<SharedString>, cursor_offset: Point<Pixels>) -> Self {
        Self { label: label.into(), cursor_offset }
    }
}

/// The name of the dragged item, or how many they are.
pub fn drag_preview(paths: &FileDragPaths, cursor_offset: Point<Pixels>) -> DragPreview {
    let label = match paths.entries() {
        [(path, _)] => path.file_name().map(|name| name.to_string_lossy().into_owned()).unwrap_or_default(),
        entries => format!("{} items", entries.len()),
    };
    DragPreview { label: label.into(), cursor_offset }
}
