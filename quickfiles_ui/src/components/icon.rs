use gpui::{App, Hsla, IntoElement, Radians, Rems, RenderOnce, SharedString, Styled, Transformation, Window, radians, rems, svg};
use crate::{assets::Assets, structs::ThemeExtension};

/// An icon of `assets/icons`, by file name without extension, drawn in one color.
#[derive(IntoElement)]
pub struct Icon {
    name: SharedString,
    /// `None` draws it in the theme's text color
    color: Option<Hsla>,
    size: Rems,
    rotation: Radians,
}

impl Icon {
    pub fn new(name: impl Into<SharedString>) -> Self {
        Self {
            name: name.into(),
            color: None,
            size: rems(0.85),
            rotation: radians(0.0)
        }
    }

    pub fn color(mut self, color: Hsla) -> Self {
        self.color = Some(color);
        self
    }

    pub fn size(mut self, size: Rems) -> Self {
        self.size = size;
        self
    }

    pub fn rotate(mut self, rotation: impl Into<Radians>) -> Self {
        self.rotation = rotation.into();
        self
    }
}

impl RenderOnce for Icon {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        svg()
            .path(icon_path(&self.name))
            .flex_none()
            .size(self.size)
            .with_transformation(Transformation::rotate(self.rotation))
            // An svg takes no color from its parents
            .text_color(self.color.unwrap_or(cx.theme().text))
    }
}

pub fn icon(name: impl Into<SharedString>) -> Icon {
    Icon::new(name)
}

pub fn icon_exists(name: &str) -> bool {
    Assets::get(&icon_path(name)).is_some()
}

fn icon_path(name: &str) -> SharedString {
    format!("icons/{name}.svg").into()
}
