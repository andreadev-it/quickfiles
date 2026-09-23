use gpui::{Div, ElementId, InteractiveElement, IntoElement, MouseButton, ParentElement, RenderOnce, SharedString, Stateful, StatefulInteractiveElement, StyleRefinement, Styled, div, prelude::*, px};

use crate::colors;

#[derive(IntoElement)]
pub struct Crumb {
    div: Stateful<Div>,
    label: SharedString,
    active: bool,
}

impl StatefulInteractiveElement for Crumb {}

impl InteractiveElement for Crumb {
    fn interactivity(&mut self) -> &mut gpui::Interactivity {
        self.div.interactivity()
    }
}

impl Styled for Crumb {
    fn style(&mut self) ->  &mut StyleRefinement {
        self.div.style()
    }
}

impl Crumb {
    pub fn active(mut self, active: bool) -> Self {
        self.active = active;
        self
    }
}

impl RenderOnce for Crumb {
    fn render(self, _: &mut gpui::Window, cx: &mut gpui::App) -> impl gpui::IntoElement {
        self.div
            .p_1()
            .rounded_md()
            .line_height(px(12.0))
            .when(self.active, |d| d.text_color(colors::TEXT_HIGHLIGHTED))
            .when(!self.active, |d|
                d.hover(|d| d
                    .bg(colors::BACKGROUND)
                    .cursor_pointer()
                )
            )
            .child(self.label)
    }
}

pub fn crumb(id: impl Into<ElementId>, label: impl Into<SharedString>) -> Crumb {
    Crumb {
        active: false,
        label: label.into(),
        div: div().id(id)
    }
}
