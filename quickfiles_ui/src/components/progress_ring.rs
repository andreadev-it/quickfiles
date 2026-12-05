use std::f32::consts::TAU;
use gpui::{App, Hsla, IntoElement, ParentElement, PathBuilder, Pixels, Point, RenderOnce, Styled, Window, canvas, div, point, px};

use crate::structs::ThemeExtension;

const DEFAULT_SIZE: f32 = 14.0;

/// A ring filled clockwise from the top by `percent`, from 0 to 100; the values
/// outside are clamped. Disabled, it shows only a faded ring.
#[derive(IntoElement)]
pub struct ProgressRing {
    percent: f32,
    size: Pixels,
    disabled: bool,
}

impl ProgressRing {
    pub fn new(percent: f32) -> Self {
        Self { percent, size: px(DEFAULT_SIZE), disabled: false }
    }

    /// The width and height of the ring.
    pub fn size(mut self, size: Pixels) -> Self {
        self.size = size;
        self
    }

    /// For when there is nothing in progress.
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }
}

impl RenderOnce for ProgressRing {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = *cx.theme();
        let track = if self.disabled { theme.text_muted.opacity(0.4) } else { theme.border };
        let fraction = if self.disabled { 0.0 } else { self.percent.clamp(0.0, 100.0) / 100.0 };
        let progress = theme.progress;
        let stroke = (self.size * 0.15).max(px(1.5));
        div()
            .size(self.size)
            .flex_none()
            .child(
                canvas(|_, _, _| {}, move |bounds, _, window, _| {
                    let center = bounds.center();
                    let radius = (bounds.size.width.min(bounds.size.height) - stroke) / 2.0;
                    paint_arc(center, radius, stroke, 1.0, track, window);
                    if fraction > 0.0 {
                        paint_arc(center, radius, stroke, fraction, progress, window);
                    }
                })
                .size_full()
            )
    }
}

/// Strokes `fraction` of the circle, clockwise from the top.
fn paint_arc(center: Point<Pixels>, radius: Pixels, stroke: Pixels, fraction: f32, color: Hsla, window: &mut Window) {
    let at = |turn: f32| {
        let angle = turn * TAU;
        point(center.x + radius * angle.sin(), center.y - radius * angle.cos())
    };
    let radii = point(radius, radius);
    let mut path = PathBuilder::stroke(stroke);
    path.move_to(at(0.0));
    // An arc can't end where it starts: a whole circle is two halves
    if fraction >= 1.0 {
        path.arc_to(radii, px(0.0), false, true, at(0.5));
        path.arc_to(radii, px(0.0), false, true, at(0.0));
    } else {
        path.arc_to(radii, px(0.0), fraction > 0.5, true, at(fraction));
    }
    if let Ok(path) = path.build() {
        window.paint_path(path, color);
    }
}
