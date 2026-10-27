use std::ops::Range;
use gpui::{BorderStyle, Div, ElementId, Entity, canvas, outline, point, px, size, Bounds, FontWeight, ParentElement, Stateful, Styled, div, prelude::*, rems};
use quickfiles_core::files::{ItemType, QuickItem};
use crate::colors;
use crate::components::TextInput;

#[derive(IntoElement)]
pub struct Item {
    pub entry: QuickItem,
    div: Stateful<Div>,
    /// Number shown before the name, and the digits to reserve for it
    line_number: Option<(usize, usize)>,
    /// Shown in place of the name while it is being edited
    name_input: Option<Entity<TextInput>>,
    /// Byte ranges of the name to outline
    highlights: Vec<Range<usize>>,
}

impl Item {
    /// Shows `number` before the name, right aligned in a space wide `digits` characters
    /// so that the names of all the rows line up.
    pub fn line_number(mut self, number: usize, digits: usize) -> Self {
        self.line_number = Some((number, digits));
        self
    }

    pub fn highlights(mut self, ranges: Vec<Range<usize>>) -> Self {
        self.highlights = ranges;
        self
    }

    pub fn name_input(mut self, input: Option<Entity<TextInput>>) -> Self {
        self.name_input = input;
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
            .map(|d| match self.name_input {
                Some(input) => d.child(div().flex_1().child(input)),
                None => d.child(name_with_highlights(self.entry.file_name().into_owned(), self.highlights)),
            })
    }
}

pub fn item(id: impl Into<ElementId>, entry: QuickItem) -> Item {
    Item {
        entry,
        div: div().id(id),
        line_number: None,
        name_input: None,
        highlights: Vec::new(),
    }
}

/// The name, with an outline drawn over each highlighted range so the letters don't move.
fn name_with_highlights(name: String, highlights: Vec<Range<usize>>) -> impl IntoElement {
    let outlines = (!highlights.is_empty()).then(|| {
        let name = name.clone();
        canvas(|_, _, _| {}, move |bounds, _, window, _| {
            // Painted inside the row, so this is the style the name is drawn with
            let text_style = window.text_style();
            let font_size = text_style.font_size.to_pixels(window.rem_size());
            let run = text_style.to_run(name.len());
            let shaped = window.text_system().shape_line(name.clone().into(), font_size, &[run], None);
            for range in &highlights {
                let start = shaped.x_for_index(range.start);
                let end = shaped.x_for_index(range.end);
                let rect = Bounds::new(point(bounds.left() + start, bounds.top()), size(end - start, bounds.size.height));
                window.paint_quad(outline(rect, colors::MATCH_BORDER, BorderStyle::Solid));
            }
        })
        .absolute()
        .top(px(0.))
        .left(px(0.))
        .size_full()
    });
    div().relative().child(name).children(outlines)
}
