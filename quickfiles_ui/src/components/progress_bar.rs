use gpui::{App, IntoElement, ParentElement, RenderOnce, Styled, Window, div, relative};

use crate::colors;

/// A thin bar filled by `percent`, from 0 to 100; the values outside are clamped.
#[derive(IntoElement)]
pub struct ProgressBar {
    percent: f32,
}

impl ProgressBar {
    pub fn new(percent: f32) -> Self {
        Self { percent }
    }
}

impl RenderOnce for ProgressBar {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        div()
            .h_1()
            .w_full()
            .rounded_full()
            .bg(colors::BACKGROUND_ALT)
            .child(
                div()
                    .h_full()
                    .w(relative(self.percent.clamp(0.0, 100.0) / 100.0))
                    .rounded_full()
                    .bg(colors::PROGRESS)
            )
    }
}
