use gpui::{Div, ElementId, FontWeight, ParentElement, Stateful, Styled, div, prelude::*, rems};
use quickfiles_core::files::{ItemType, QuickItem};
use crate::colors;

#[derive(IntoElement)]
pub struct Item {
    pub entry: QuickItem,
    div: Stateful<Div>,
    /// Number shown before the name, and the digits to reserve for it
    line_number: Option<(usize, usize)>,
}

impl Item {
    /// Shows `number` before the name, right aligned in a space wide `digits` characters
    /// so that the names of all the rows line up.
    pub fn line_number(mut self, number: usize, digits: usize) -> Self {
        self.line_number = Some((number, digits));
        self
    }
}

impl StatefulInteractiveElement for Item {}

impl Styled for Item {
    fn style(&mut self) -> &mut gpui::StyleRefinement {
        self.div.style()
    }
}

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
            // Every row has a border, so that the ones that show it keep the same height
            .border_1()
            .px_2()
            .w_full()
            .flex()
            .flex_row()
            .gap_2()
            .when_some(self.line_number, |d, (number, digits)| d.child(
                div()
                    .flex_none()
                    // An approximation of the width of a digit
                    .w(rems(0.6 * digits as f32))
                    .text_right()
                    .text_color(colors::TEXT_MUTED)
                    .font_weight(FontWeight::NORMAL)
                    .child(number.to_string())
            ))
            .child(self.entry.file_name().into_owned())
    }
}

pub fn item(id: impl Into<ElementId>, entry: QuickItem) -> Item {
    Item {
        entry,
        div: div().id(id),
        line_number: None,
    }
}
