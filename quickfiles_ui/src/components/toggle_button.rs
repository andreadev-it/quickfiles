use std::sync::Arc;
use gpui::{App, ElementId, IntoElement, MouseButton, ParentElement, RenderOnce, SharedString, Styled, Window, div, prelude::*};
use crate::colors;
use crate::components::EventHandler;

/// A small button with a label, faded while it is off.
#[derive(IntoElement)]
pub struct ToggleButton {
    id: ElementId,
    label: SharedString,
    active: bool,
    on_click: Option<EventHandler<()>>,
}

impl ToggleButton {
    pub fn new(id: impl Into<ElementId>, label: impl Into<SharedString>, active: bool) -> Self {
        Self { id: id.into(), label: label.into(), active, on_click: None }
    }

    pub fn on_click(mut self, handler: impl Fn((), &mut Window, &mut App) + 'static) -> Self {
        self.on_click = Some(Arc::new(handler));
        self
    }
}

impl RenderOnce for ToggleButton {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        let on_click = self.on_click;
        div()
            .id(self.id)
            .px_1()
            .rounded_sm()
            .opacity(if self.active { 1.0 } else { 0.4 })
            .hover(|el| el.bg(colors::BACKGROUND_ACTIVE))
            .on_mouse_down(MouseButton::Left, move |_, window, cx| {
                if let Some(handler) = &on_click {
                    handler((), window, cx);
                }
            })
            .child(self.label)
    }
}
