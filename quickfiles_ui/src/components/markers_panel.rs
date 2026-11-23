use std::path::PathBuf;
use gpui::{Entity, EventEmitter, InteractiveElement, MouseButton, ParentElement, Render, Styled, div, prelude::FluentBuilder};

use quickfiles_core::config::Config;
use crate::structs::ThemeExtension;
use crate::components::{KeyHint, SidebarSection, icon, icon_exists};
use crate::features::markers::navigate_to_marker;
use crate::features::transfer::{ItemsDropped, receive_drops};
use crate::input::{self, InputState, Operator};
use crate::structs::{DEFAULT_MARKER_ICON, Markers, StateExtension};

pub struct MarkersPanel {
    markers: Entity<Markers>,
    input_state: Entity<InputState>,
    config: Entity<Config>,
}

impl EventEmitter<ItemsDropped> for MarkersPanel {}

impl MarkersPanel {
    pub fn new(cx: &mut gpui::Context<Self>) -> Self {
        let markers = cx.state().markers.clone();
        cx.observe(&markers, |_, _, cx| cx.notify()).detach();
        // To show the letters while a marker is being chosen
        let input_state = input::input_state(cx);
        cx.observe(&input_state, |_, _, cx| cx.notify()).detach();
        let config = cx.state().config.clone();
        cx.observe(&config, |_, _, cx| cx.notify()).detach();
        Self { markers, input_state, config }
    }
}

impl Render for MarkersPanel {
    fn render(&mut self, _: &mut gpui::Window, cx: &mut gpui::prelude::Context<Self>) -> impl gpui::prelude::IntoElement {
        let theme = *cx.theme();
        let show_hints = self.config.read(cx).markers.always_show_hints || matches!(
            self.input_state.read(cx).pending_operator(),
            Some(Operator::SetMarker | Operator::GoToMarker | Operator::DeleteMarker)
        );
        let rows = self.markers.read(cx).iter().map(|marker| {
            let letter = marker.letter;
            let path = &marker.path;
            let destination = path.clone();
            let icon_name = if icon_exists(&marker.icon) { marker.icon.as_str() } else { DEFAULT_MARKER_ICON };
            div()
                // Hover needs an id: GPUI keeps the hover state per element id
                .id(("marker", letter as u64))
                .hover(|div| div.bg(theme.hover_background))
                .on_mouse_down(MouseButton::Left, move |_, _, cx| navigate_to_marker(letter, cx))
                .flex()
                .flex_row()
                .items_center()
                .gap_2()
                .px_2()
                .child(icon(icon_name.to_string()))
                .child(
                    div()
                        .flex_grow_1()
                        // Without it the text never shrinks below its own width, so the ellipsis never appears
                        .min_w_0()
                        .overflow_hidden()
                        .whitespace_nowrap()
                        .text_ellipsis()
                        // A path without a last component ("/") is shown whole
                        .child(path.file_name().unwrap_or(path.as_os_str()).to_string_lossy().to_string())
                )
                .child(KeyHint::new(letter.to_string(), show_hints))
                .map(|row| receive_drops(row, cx.listener(move |_, paths: &[PathBuf], window, cx| {
                    cx.emit(ItemsDropped::new(paths.to_vec(), destination.clone(), window));
                })))
        }).collect::<Vec<_>>();

        SidebarSection::new("Markers").children(rows)
    }
}
