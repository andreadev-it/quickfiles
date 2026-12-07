use std::path::PathBuf;
use gpui::{Entity, EventEmitter, InteractiveElement, ParentElement, Render, StatefulInteractiveElement, Styled, div, prelude::FluentBuilder};

use quickfiles_core::config::Config;
use crate::structs::ThemeExtension;
use crate::components::{KeyHint, SidebarSection, icon};
use crate::features::markers::open_marker;
use crate::features::transfer::{ItemsDropped, receive_drops};
use crate::input::{self, InputState, Operator};
use crate::structs::{Markers, StateExtension};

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
            let destination = marker.path.clone();
            let folder = marker.path.clone();
            div()
                // Hover needs an id: GPUI keeps the hover state per element id
                .id(("marker", marker.id.as_u64()))
                .hover(|div| div.bg(theme.hover_background))
                // On release, so that pressing on a marker to drag it doesn't open it
                .on_click(move |_, _, cx| open_marker(folder.clone(), cx))
                .flex()
                .flex_row()
                .items_center()
                .gap_2()
                .px_2()
                .child(icon(marker.icon_name().to_string()))
                .child(
                    div()
                        .flex_grow_1()
                        // Without it the text never shrinks below its own width, so the ellipsis never appears
                        .min_w_0()
                        .overflow_hidden()
                        .whitespace_nowrap()
                        .text_ellipsis()
                        .child(marker.name())
                )
                .children(marker.letter.map(|letter| KeyHint::new(letter.to_string(), show_hints)))
                .map(|row| receive_drops(row, cx.listener(move |_, paths: &[PathBuf], window, cx| {
                    cx.emit(ItemsDropped::new(paths.to_vec(), destination.clone(), window));
                })))
        }).collect::<Vec<_>>();

        SidebarSection::new("Markers").children(rows)
    }
}
