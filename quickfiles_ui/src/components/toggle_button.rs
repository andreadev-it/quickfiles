use std::sync::Arc;
use gpui::{App, rems, ElementId, IntoElement, MouseButton, ParentElement, RenderOnce, SharedString, Styled, Window, div, prelude::*};
use crate::structs::ThemeExtension;
use crate::components::{EventHandler, icon};

/// A small button with an icon, faded while it is off.
#[derive(IntoElement)]
pub struct ToggleButton {
    id: ElementId,
    icon: SharedString,
    active: bool,
    on_click: Option<EventHandler<()>>,
}

impl ToggleButton {
    pub fn new(id: impl Into<ElementId>, icon: impl Into<SharedString>, active: bool) -> Self {
        Self { id: id.into(), icon: icon.into(), active, on_click: None }
    }

    pub fn on_click(mut self, handler: impl Fn((), &mut Window, &mut App) + 'static) -> Self {
        self.on_click = Some(Arc::new(handler));
        self
    }
}

impl RenderOnce for ToggleButton {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = *cx.theme();
        let on_click = self.on_click;
        div()
            .id(self.id)
            .flex()
            .items_center()
            .p_1()
            .rounded_sm()
            .opacity(if self.active { 1.0 } else { 0.4 })
            .hover(|el| el.bg(theme.hover_background))
            .on_mouse_down(MouseButton::Left, move |_, window, cx| {
                if let Some(handler) = &on_click {
                    handler((), window, cx);
                }
            })
            .child(icon(self.icon).size(rems(0.7)))
    }
}
