use gpui::{Div, ElementId, FocusHandle, Focusable, Font, FontWeight, ParentElement, Render, Stateful, Styled, div, prelude::* };
use crate::{colors::{self, BACKGROUND_ACTIVE}, structs::{ItemType, QuickItem}};

#[derive(IntoElement)]
pub struct Item {
    pub entry: QuickItem,
    div: Stateful<Div>,
    is_current: bool,
    is_selected: bool,
}

impl Item {
    pub fn is_current(mut self) -> Self {
        self.is_current = true;
        self
    }

    pub fn is_selected(mut self) -> Self {
        self.is_selected = true;
        self
    }
}

impl StatefulInteractiveElement for Item {}

impl InteractiveElement for Item {
    fn interactivity(&mut self) -> &mut gpui::Interactivity {
        self.div.interactivity()
    }
}

impl RenderOnce for Item {
    fn render(self, _: &mut gpui::Window, _: &mut gpui::App) -> impl IntoElement {
        self.div
            .when(self.entry.item_type == ItemType::Directory, 
                |d| d.text_color(colors::TEXT_COLOR_DIR)
                    .font_weight(FontWeight::BOLD)
            )
            .when(self.is_current, |d| d.bg(BACKGROUND_ACTIVE))
            .when(
                self.is_selected, |d| d
                    .text_color(colors::BACKGROUND_ACTIVE)
                    .bg(colors::TEXT)
            )
            .hover(|d| d.bg(colors::BACKGROUND_ACTIVE))
            .px_2()
            .child(self.entry.file_name.clone())
    }
}

pub fn item(id: impl Into<ElementId>, entry: QuickItem) -> Item {
    Item {
        entry,
        div: div().id(id),
        is_current: false,
        is_selected: false
    }
}
