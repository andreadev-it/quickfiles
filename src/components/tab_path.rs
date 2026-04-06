use std::path::{Path, PathBuf};
use gpui::{div, px, ParentElement, Render, Styled};

use crate::colors;

pub struct TabPath {
    path: PathBuf
}

impl TabPath {
    pub fn new(path: PathBuf) -> Self {
        Self { path: path }
    }
}

impl Render for TabPath {
    fn render(&mut self, window: &mut gpui::Window, cx: &mut gpui::Context<Self>) -> impl gpui::IntoElement {
        div()
            .flex()
            .flex_row()
            .gap_1()
            .p_1()
            .bg(colors::BACKGROUND_ALT)
            .text_size(px(12.0))
            .children(
                self.path.components()
                    .filter(|comp| match comp {
                        std::path::Component::Normal(_) => true,
                        std::path::Component::Prefix(_) => true,
                        _ => false
                    })
                    .map(|val| div()
                        .px_1()
                        .bg(colors::BACKGROUND)
                        .rounded_md()
                        .child(val.as_os_str().to_string_lossy().to_string())
                    )
            )
    }
}
