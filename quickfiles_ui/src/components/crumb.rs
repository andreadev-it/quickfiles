use gpui::{Div, ElementId, InteractiveElement, IntoElement, ParentElement, RenderOnce, SharedString, Stateful, StatefulInteractiveElement, StyleRefinement, Styled, div, prelude::*, px, rems};

use crate::structs::ThemeExtension;
use crate::components::icon;

#[derive(IntoElement)]
pub struct Crumb {
    div: Stateful<Div>,
    label: SharedString,
    icon: Option<SharedString>,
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

    pub fn icon(mut self, name: impl Into<SharedString>) -> Self {
        self.icon = Some(name.into());
        self
    }
}

impl RenderOnce for Crumb {
    fn render(self, _: &mut gpui::Window, cx: &mut gpui::App) -> impl gpui::IntoElement {
        let theme = *cx.theme();
        let is_device = self.icon.is_some();
        self.div
            .p_1()
            .rounded_md()
            .line_height(px(12.0))
            .when(self.active, |d| d.text_color(theme.text_highlighted))
            .when(!self.active, |d|
                d.hover(|d| d
                    .bg(theme.background)
                    .cursor_pointer()
                )
            )
            .flex()
            .flex_row()
            .items_center()
            .gap_1()
            .children(self.icon.map(icon))
            .child(
                div()
                    // About ten characters keep a long device name from crowding the path
                    .when(is_device, |d| d.max_w(rems(6.0)))
                    .overflow_hidden()
                    .whitespace_nowrap()
                    .text_ellipsis()
                    .child(self.label)
            )
    }
}

pub fn crumb(id: impl Into<ElementId>, label: impl Into<SharedString>) -> Crumb {
    Crumb {
        active: false,
        label: label.into(),
        icon: None,
        div: div().id(id)
    }
}
