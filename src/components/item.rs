use gpui::{FocusHandle, Focusable, FontWeight, ParentElement, Render, Styled, div, prelude::*, Font };
use crate::{colors, structs::{ItemType, QuickItem}};

pub struct Item {
    pub entry: QuickItem,
    pub focus_handle: FocusHandle
}

impl Item {
    pub fn new(entry: QuickItem, cx: &mut Context<Self>) -> Self {
        Self {
            entry,
            focus_handle: cx.focus_handle()
        }
    }
}

impl Focusable for Item {
    fn focus_handle(&self, cx: &gpui::App) -> FocusHandle {
        self.focus_handle.clone()
    }
}

impl Render for Item {
    fn render(&mut self, window: &mut gpui::Window, cx: &mut gpui::Context<Self>) -> impl gpui::IntoElement {
        div()
            .track_focus(&self.focus_handle(cx))
            .when(self.entry.item_type == ItemType::Directory, 
                |d| d.text_color(colors::TEXT_COLOR_DIR)
                    .font_weight(FontWeight::BOLD)
            )
            .px_2()
            .child(self.entry.file_name.clone())
    }
}
