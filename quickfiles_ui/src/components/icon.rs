use gpui::{App, Hsla, IntoElement, Radians, Rems, RenderOnce, SharedString, Styled, Transformation, Window, radians, rems, svg};
use crate::assets::{Assets, is_user_icon, user_icon_names};
use crate::structs::ThemeExtension;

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

/// Among the application's icons or the user's.
pub fn icon_exists(name: &str) -> bool {
    is_user_icon(name) || Assets::get(&icon_path(name)).is_some()
}

/// The names of all the icons, the application's and the user's, in
/// alphabetical order; a user's icon replacing one of the application is listed once.
pub fn icon_names() -> Vec<String> {
    let mut names: Vec<String> = Assets::iter()
        .filter_map(|path| Some(path.strip_prefix("icons/")?.strip_suffix(".svg")?.to_string()))
        .chain(user_icon_names())
        .collect();
    names.sort();
    names.dedup();
    names
}

fn icon_path(name: &str) -> SharedString {
    format!("icons/{name}.svg").into()
}
