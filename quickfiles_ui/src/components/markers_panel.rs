use std::path::PathBuf;
use gpui::{Context, MouseDownEvent, InteractiveElement, MouseButton, ParentElement, StatefulInteractiveElement, Styled, Window, div, prelude::FluentBuilder};

use crate::structs::ThemeExtension;
use crate::components::{KeyHint, Sidebar, SidebarEntry, SidebarSection, icon};
use crate::features::transfer::{ItemsDropped, receive_drops};
use crate::input::Operator;

/// The markers of the sidebar, in a list that scrolls when they don't fit.
pub fn markers_section(sidebar: &Sidebar, window: &mut Window, cx: &mut Context<Sidebar>) -> SidebarSection {
    let theme = *cx.theme();
    let show_hints = sidebar.config.read(cx).markers.always_show_hints || matches!(
        sidebar.input_state.read(cx).pending_operator(),
        Some(Operator::AddMarker | Operator::GoToMarker | Operator::DeleteMarker)
    );
    let rows = sidebar.markers.read(cx).iter().map(|marker| {
        let entry = SidebarEntry::Marker(marker.id);
        let destination = marker.path.clone();
        div()
            // Hover needs an id: GPUI keeps the hover state per element id
            .id(("marker", marker.id.as_u64()))
            .map(|row| match sidebar.shows_cursor_on(entry, window, cx) {
                true => row.bg(theme.hover_background),
                false => row.hover(|row| row.bg(theme.hover_background)),
            })
            // On release, so that pressing on a marker to drag it doesn't open it
            .on_click(cx.listener(move |this, _, window, cx| this.open_entry(entry, window, cx)))
            .on_mouse_down(MouseButton::Right, cx.listener(move |this, evt: &MouseDownEvent, window, cx| {
                this.open_marker_menu(entry, evt.position, window, cx);
            }))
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

    // Twice the disks' room: they are usually more
    SidebarSection::new("markers", "Markers").grow(2.0).scroll_handle(sidebar.markers_scroll.clone()).children(rows)
}
