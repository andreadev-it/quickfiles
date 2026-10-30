use gpui::{App, Hsla, IntoElement, Rems, RenderOnce, SharedString, Styled, Window, rems, svg};
use crate::assets::Assets;

/// An icon of `assets/icons`, by file name without extension, drawn in one color.
#[derive(IntoElement)]
pub struct Icon {
    name: SharedString,
    color: Hsla,
    size: Rems,
}

impl Icon {
    pub fn new(name: impl Into<SharedString>, color: Hsla) -> Self {
        Self { name: name.into(), color, size: rems(0.85) }
    }

    pub fn size(mut self, size: Rems) -> Self {
        self.size = size;
        self
    }
}

impl RenderOnce for Icon {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        svg()
            .path(icon_path(&self.name))
            .flex_none()
            .size(self.size)
            // An svg takes no color from its parents
            .text_color(self.color)
    }
}

pub fn icon_exists(name: &str) -> bool {
    Assets::get(&icon_path(name)).is_some()
}

fn icon_path(name: &str) -> SharedString {
    format!("icons/{name}.svg").into()
}
