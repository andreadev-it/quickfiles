use std::ops::Range;
use std::time::Duration;
use gpui::{BorderStyle, Div, ElementId, Entity, canvas, outline, point, px, size, Bounds, FontWeight, ParentElement, Rems, SharedString, Stateful, Styled, div, prelude::*, rems};
use quickfiles_core::files::{ItemType, QuickItem};
use crate::structs::{Theme, ThemeExtension};
use crate::components::{TextInput, icon, item_tooltip};

/// Longer than GPUI's default, so moving the mouse across the list doesn't open one at every row
const TOOLTIP_DELAY: Duration = Duration::from_secs(1);

#[derive(IntoElement)]
pub struct Item {
    pub entry: QuickItem,
    div: Stateful<Div>,
    /// Number shown before the name, and the digits to reserve for it
    line_number: Option<(Option<usize>, usize)>,
    /// Shown in place of the name while it is being edited
    name_input: Option<Entity<TextInput>>,
    /// Byte ranges of the name to outline
    highlights: Vec<Range<usize>>,
    /// Columns after the name, shown when set even if empty, so that they line up
    size: Option<SharedString>,
    date: Option<SharedString>,
}

impl Item {
    /// Shows `number` before the name, right aligned in a space wide `digits` characters
    /// so that the names of all the rows line up.
    pub fn line_number(mut self, number: usize, digits: usize) -> Self {
        self.line_number = Some((Some(number), digits));
        self
    }

    /// Leaves the space of a line number without showing one.
    pub fn line_number_space(mut self, digits: usize) -> Self {
        self.line_number = Some((None, digits));
        self
    }

    pub fn size(mut self, size: Option<SharedString>) -> Self {
        self.size = size;
        self
    }

    pub fn date(mut self, date: Option<SharedString>) -> Self {
        self.date = date;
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
    fn render(self, _: &mut gpui::Window, cx: &mut gpui::App) -> impl IntoElement {
        let theme = *cx.theme();
        let tooltip = self.name_input.is_none().then(|| item_tooltip(self.entry.clone()));
        self.div
            // It would cover the name being edited
            .when_some(tooltip, |d, tooltip| d.tooltip(tooltip).tooltip_show_delay(TOOLTIP_DELAY))
            .when(self.entry.item_type == ItemType::Directory, 
                |d| d.text_color(theme.folder_text)
                    .font_weight(FontWeight::BOLD)
            )
            // Every row has a border, so that the ones that show it keep the same height
            .border_1()
            .px_2()
            .w_full()
            .flex()
            .flex_row()
            .items_center()
            .gap_2()
            .when_some(self.line_number, |d, (number, digits)| d.child(
                div()
                    .flex_none()
                    // An approximation of the width of a digit
                    .w(rems(0.6 * digits as f32))
                    .text_right()
                    .text_color(theme.text_muted)
                    .font_weight(FontWeight::NORMAL)
                    .children(number.map(|number| number.to_string()))
            ))
            .map(|d| {
                let is_dir = self.entry.is_dir();
                let color = if is_dir { theme.folder_text } else { theme.text };
                d.child(icon(if is_dir { "folder" } else { "file" }).color(color))
            })
            // Long names are cut, so the row stays one line and the columns stay visible
            .child(div().flex_1().min_w_0().overflow_hidden().whitespace_nowrap().text_ellipsis().map(|d| match self.name_input {
                Some(input) => d.child(input),
                None => d.child(name_with_highlights(self.entry.file_name().into_owned(), self.highlights)),
            }))
            .when_some(self.size, |d, size| d.child(column(size, rems(5.), &theme)))
            .when_some(self.date, |d, date| d.child(column(date, rems(8.5), &theme)))
    }
}

pub fn item(id: impl Into<ElementId>, entry: QuickItem) -> Item {
    Item {
        entry,
        div: div().id(id),
        line_number: None,
        name_input: None,
        highlights: Vec::new(),
        size: None,
        date: None,
    }
}

fn column(text: SharedString, width: Rems, theme: &Theme) -> impl IntoElement {
    div()
        .flex_none()
        .w(width)
        .text_right()
        .text_color(theme.text_muted)
        .font_weight(FontWeight::NORMAL)
        .child(text)
}

/// The name, with an outline drawn over each highlighted range so the letters don't move.
fn name_with_highlights(name: String, highlights: Vec<Range<usize>>) -> impl IntoElement {
    let outlines = (!highlights.is_empty()).then(|| {
        let name = name.clone();
        canvas(|_, _, _| {}, move |bounds, _, window, cx| {
            // Painted inside the row, so this is the style the name is drawn with
            let text_style = window.text_style();
            let font_size = text_style.font_size.to_pixels(window.rem_size());
            let run = text_style.to_run(name.len());
            let shaped = window.text_system().shape_line(name.clone().into(), font_size, &[run], None);
            for range in &highlights {
                let start = shaped.x_for_index(range.start);
                let end = shaped.x_for_index(range.end);
                let rect = Bounds::new(point(bounds.left() + start, bounds.top()), size(end - start, bounds.size.height));
                window.paint_quad(outline(rect, cx.theme().match_border, BorderStyle::Solid));
            }
        })
        .absolute()
        .top(px(0.))
        .left(px(0.))
        .size_full()
    });
    div().relative().child(name).children(outlines)
}
