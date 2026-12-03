use gpui::{App, ClickEvent, ElementId, Hsla, IntoElement, ParentElement, Rems, RenderOnce, SharedString, Styled, Window, div, prelude::*};
use crate::structs::ThemeExtension;
use crate::components::icon;

type ClickHandler = Box<dyn Fn(&ClickEvent, &mut Window, &mut App)>;

#[derive(Clone, Copy, Default, PartialEq, Eq)]
pub enum ButtonVariant {
    /// No border nor background until hovered, for small icon buttons
    #[default]
    Flat,
    /// With a border, for the choices of a dialog
    Outlined,
    /// Outlined and highlighted, for the choice made by Enter
    Primary,
}

/// A button with an icon, a label or both.
#[derive(IntoElement)]
pub struct Button {
    id: ElementId,
    icon: Option<SharedString>,
    icon_color: Option<Hsla>,
    icon_size: Option<Rems>,
    label: Option<SharedString>,
    variant: ButtonVariant,
    /// `Some` for a button that is on or off: faded while off
    toggle_state: Option<bool>,
    on_click: Option<ClickHandler>,
}

impl Button {
    pub fn icon(mut self, name: impl Into<SharedString>) -> Self {
        self.icon = Some(name.into());
        self
    }

    pub fn icon_color(mut self, color: Hsla) -> Self {
        self.icon_color = Some(color);
        self
    }

    pub fn icon_size(mut self, size: Rems) -> Self {
        self.icon_size = Some(size);
        self
    }

    pub fn label(mut self, label: impl Into<SharedString>) -> Self {
        self.label = Some(label.into());
        self
    }

    pub fn variant(mut self, variant: ButtonVariant) -> Self {
        self.variant = variant;
        self
    }

    pub fn toggle_state(mut self, on: bool) -> Self {
        self.toggle_state = Some(on);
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
        let icon = self.icon.map(|name| {
            let icon = icon(name);
            let icon = match self.icon_color {
                Some(color) => icon.color(color),
                None => icon,
            };
            match self.icon_size {
                Some(size) => icon.size(size),
                None => icon,
            }
        });
        div()
            .id(self.id)
            .flex()
            .flex_none()
            .items_center()
            .gap_1()
            .rounded_sm()
            .cursor_pointer()
            .map(|el| match self.variant {
                ButtonVariant::Flat => el.p_0p5(),
                ButtonVariant::Outlined | ButtonVariant::Primary => el.px_3().py_1().border_1().border_color(theme.border),
            })
            .map(|el| match self.variant {
                ButtonVariant::Primary => el.bg(theme.selected_background),
                ButtonVariant::Flat | ButtonVariant::Outlined => el.hover(|el| el.bg(theme.hover_background)),
            })
            .when(self.toggle_state == Some(false), |el| el.opacity(0.4))
            .children(icon)
            .children(self.label)
            .when_some(self.on_click, |el, handler| el.on_click(handler))
    }
}

pub fn button(id: impl Into<ElementId>) -> Button {
    Button {
        id: id.into(),
        icon: None,
        icon_color: None,
        icon_size: None,
        label: None,
        variant: ButtonVariant::default(),
        toggle_state: None,
        on_click: None,
    }
}
