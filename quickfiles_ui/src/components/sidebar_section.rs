use gpui::{AnyElement, App, Div, ElementId, Stateful, InteractiveElement, IntoElement, ParentElement, RenderOnce, ScrollHandle, SharedString, StatefulInteractiveElement, Styled, Window, div, prelude::FluentBuilder, px};

use crate::structs::ThemeExtension;

/// Below it a section stops shrinking: the title and about one row stay visible.
const MIN_HEIGHT: f32 = 56.0;

type RowsDecorator = Box<dyn FnOnce(Stateful<Div>) -> Stateful<Div>>;

/// A titled group of rows of the sidebar. The sections share the sidebar's
/// height by their `grow` factor, whatever their rows, down to a minimum;
/// the rows that don't fit scroll.
#[derive(IntoElement)]
pub struct SidebarSection {
    id: ElementId,
    title: SharedString,
    children: Vec<AnyElement>,
    grow: f32,
    scroll_handle: Option<ScrollHandle>,
    decorate_rows: Option<RowsDecorator>,
}

impl SidebarSection {
    pub fn new(id: impl Into<ElementId>, title: impl Into<SharedString>) -> Self {
        Self { id: id.into(), title: title.into(), children: Vec::new(), grow: 1.0, scroll_handle: None, decorate_rows: None }
    }

    /// Its share of the sidebar's height, against the other sections' (1 by default).
    pub fn grow(mut self, grow: f32) -> Self {
        self.grow = grow;
        self
    }

    /// Changes the element around the rows, which fills the section below its
    /// title, like to receive what is dropped past the last row.
    pub fn decorate_rows(mut self, decorate: impl FnOnce(Stateful<Div>) -> Stateful<Div> + 'static) -> Self {
        self.decorate_rows = Some(Box::new(decorate));
        self
    }

    /// Scrolls through `handle`, whose items are the rows.
    pub fn scroll_handle(mut self, handle: ScrollHandle) -> Self {
        self.scroll_handle = Some(handle);
        self
    }
}

impl ParentElement for SidebarSection {
    fn extend(&mut self, elements: impl IntoIterator<Item = AnyElement>) {
        self.children.extend(elements);
    }
}

impl RenderOnce for SidebarSection {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = *cx.theme();
        let rows = div()
            .id(self.id)
            .flex()
            .flex_col()
            // No gap: the rows touch, so that the hover and the drops have no holes between them
            .py_1()
            // Without it the rows never get shorter than their content, so they never scroll
            .min_h_0()
            .overflow_y_scroll()
            .when_some(self.scroll_handle, |rows, handle| rows.track_scroll(&handle))
            .flex_1()
            .children(self.children);
        let rows = match self.decorate_rows {
            Some(decorate) => decorate(rows),
            None => rows,
        };
        div()
            .flex()
            .flex_col()
            .min_h(px(MIN_HEIGHT))
            .border_b_1()
            .border_color(theme.border)
            // From no height, so that the share doesn't depend on the rows
            .flex_basis(px(0.0))
            .flex_grow(self.grow)
            .child(
                div()
                    .flex_none()
                    .bg(theme.panel_background)
                    .px_2()
                    .py_1()
                    .border_b_1()
                    .border_color(theme.border)
                    .child(self.title)
            )
            .child(rows)
    }
}
