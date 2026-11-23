use gpui::{App, IntoElement, ParentElement, RenderOnce, Styled, Window, div, relative};

use crate::structs::ThemeExtension;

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
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = *cx.theme();
        div()
            .h_1()
            .w_full()
            .rounded_full()
            .bg(theme.panel_background)
            .child(
                div()
                    .h_full()
                    .w(relative(self.percent.clamp(0.0, 100.0) / 100.0))
                    .rounded_full()
                    .bg(theme.progress)
            )
    }
}
