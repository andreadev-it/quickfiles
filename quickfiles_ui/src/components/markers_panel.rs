use gpui::{Entity, FontWeight, InteractiveElement, MouseButton, ParentElement, Render, Styled, div};

use quickfiles_core::config::Config;
use crate::colors;
use crate::features::markers::navigate_to_marker;
use crate::input::{self, InputState, Operator};
use crate::structs::{AppState, Markers};

pub struct MarkersPanel {
    markers: Entity<Markers>,
    input_state: Entity<InputState>,
    config: Entity<Config>,
}

impl MarkersPanel {
    pub fn new(cx: &mut gpui::Context<Self>) -> Self {
        let markers = cx.global::<AppState>().markers.clone();
        cx.observe(&markers, |_, _, cx| cx.notify()).detach();
        // To show the letters while a marker is being chosen
        let input_state = input::input_state(cx);
        cx.observe(&input_state, |_, _, cx| cx.notify()).detach();
        let config = cx.global::<AppState>().config.clone();
        cx.observe(&config, |_, _, cx| cx.notify()).detach();
        Self { markers, input_state, config }
    }
}

impl Render for MarkersPanel {
    fn render(&mut self, _: &mut gpui::Window, cx: &mut gpui::prelude::Context<Self>) -> impl gpui::prelude::IntoElement {
        let show_hints = self.config.read(cx).markers.always_show_hints || matches!(
            self.input_state.read(cx).pending_operator(),
            Some(Operator::GoToMarker | Operator::DeleteMarker)
        );
        let rows = self.markers.read(cx).iter().map(|(letter, path)| {
            div()
                // Hover needs an id: GPUI keeps the hover state per element id
                .id(("marker", letter as u64))
                .hover(|div| div.bg(colors::BACKGROUND_ACTIVE))
                .on_mouse_down(MouseButton::Left, move |_, _, cx| navigate_to_marker(letter, cx))
                .flex()
                .flex_row()
                .gap_2()
                .px_2()
                .child(
                    // Ellipsis at the start keeps the end of the path visible
                    div()
                        .flex_grow_1()
                        .overflow_hidden()
                        .whitespace_nowrap()
                        .text_ellipsis_start()
                        // A path without a last component ("/") is shown whole
                        .child(path.file_name().unwrap_or(path.as_os_str()).to_string_lossy().to_string())
                )
                .child(
                    div()
                        .px_1()
                        .bg(colors::BACKGROUND_ALT)
                        .rounded_sm()
                        .border_1()
                        .border_color(colors::BORDER_COLOR)
                        .opacity(if show_hints { 1.0 } else { 0.0 })
                        .child(letter.to_string())
                )
        }).collect::<Vec<_>>();

        div()
            .child(
                div()
                    .bg(colors::BACKGROUND_ALT)
                    .px_2()
                    .border_b_1()
                    .child("Markers")
            )
            .child(
                div()
                    .min_h_10()
                    .flex()
                    .flex_col()
                    .gap_1()
                    .py_1()
                    .children(rows)
            )
            .border_b_1()
    }
}
