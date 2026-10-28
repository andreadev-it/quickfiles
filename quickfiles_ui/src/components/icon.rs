use gpui::{App, Hsla, IntoElement, RenderOnce, SharedString, Styled, Window, rems, svg};
use crate::assets::Assets;

/// An icon of `assets/icons`, by file name without extension, drawn in one color.
#[derive(IntoElement)]
pub struct Icon {
    name: SharedString,
    color: Hsla,
}

impl Icon {
    pub fn new(name: impl Into<SharedString>, color: Hsla) -> Self {
        Self { name: name.into(), color }
    }
}

impl RenderOnce for Icon {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        svg()
            .path(icon_path(&self.name))
            .flex_none()
            .size(rems(0.85))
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
