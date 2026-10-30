use std::time::Duration;
use gpui::{Animation, AnimationExt, App, ElementId, IntoElement, RenderOnce, Window, percentage};
use crate::components::icon;

/// An icon turning while something is loading.
#[derive(IntoElement)]
pub struct Spinner {
    id: ElementId,
}

impl Spinner {
    pub fn new(id: impl Into<ElementId>) -> Self {
        Self { id: id.into() }
    }
}

impl RenderOnce for Spinner {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        icon("circle-notch").with_animation(
            self.id,
            Animation::new(Duration::from_secs(1)).repeat(),
            |icon, delta| icon.rotate(percentage(delta)),
        )
    }
}

pub fn spinner(id: impl Into<ElementId>) -> Spinner {
    Spinner::new(id)
}
