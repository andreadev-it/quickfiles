use gpui::{App, ClickEvent, ElementId, IntoElement, ParentElement, RenderOnce, SharedString, Styled, Window, div, prelude::*};
use crate::structs::ThemeExtension;
use crate::components::icon;

type ClickHandler = Box<dyn Fn(&ClickEvent, &mut Window, &mut App)>;

/// A small flat button, with an icon, a label or both.
#[derive(IntoElement)]
pub struct Button {
    id: ElementId,
    icon: Option<SharedString>,
    label: Option<SharedString>,
    on_click: Option<ClickHandler>,
}

impl Button {
    pub fn icon(mut self, name: impl Into<SharedString>) -> Self {
        self.icon = Some(name.into());
        self
    }

    pub fn label(mut self, label: impl Into<SharedString>) -> Self {
        self.label = Some(label.into());
        self
    }

    pub fn on_click(mut self, handler: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static) -> Self {
        self.on_click = Some(Box::new(handler));
        self
    }
}

impl RenderOnce for Button {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = *cx.theme();
        div()
            .id(self.id)
            .flex()
            .flex_none()
            .items_center()
            .gap_1()
            .p_0p5()
            .rounded_sm()
            .cursor_pointer()
            .hover(|el| el.bg(theme.hover_background))
            .children(self.icon.map(icon))
            .children(self.label)
            .when_some(self.on_click, |el, handler| el.on_click(handler))
    }
}

pub fn button(id: impl Into<ElementId>) -> Button {
    Button { id: id.into(), icon: None, label: None, on_click: None }
}
