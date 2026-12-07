use std::path::PathBuf;
use gpui::{AppContext, Context, DragMoveEvent, MouseDownEvent, px, InteractiveElement, MouseButton, ParentElement, StatefulInteractiveElement, Styled, Window, div, prelude::FluentBuilder};

use crate::structs::ThemeExtension;
use crate::components::{DragPreview, DraggedMarker, DropSide, KeyHint, Sidebar, SidebarEntry, SidebarSection, icon};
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
        let id = marker.id;
        let entry = SidebarEntry::Marker(id);
        let destination = marker.path.clone();
        let name = marker.name();
        let drop_side = sidebar.drop_target.filter(|(target, _)| *target == id).map(|(_, side)| side);
        div()
            // Hover needs an id: GPUI keeps the hover state per element id
            .id(("marker", marker.id.as_u64()))
            .map(|row| match sidebar.shows_cursor_on(entry, window, cx) {
                true => row.bg(theme.hover_background),
                false => row.hover(|row| row.bg(theme.hover_background)),
            })
            // On release, so that pressing on a marker to drag it doesn't open it
            .on_click(cx.listener(move |this, _, window, cx| this.open_entry(entry, window, cx)))
            .on_drag(DraggedMarker { id }, move |_, cursor_offset, _, cx| cx.new(|_| DragPreview::new(name.clone(), cursor_offset)))
            .on_drag_move(cx.listener(move |this, evt: &DragMoveEvent<DraggedMarker>, _, cx| {
                if evt.bounds.contains(&evt.event.position) {
                    let side = if evt.event.position.y < evt.bounds.center().y { DropSide::Above } else { DropSide::Below };
                    this.set_drop_target((id, side), cx);
                }
            }))
            .on_drop(cx.listener(|this, dragged: &DraggedMarker, _, cx| this.drop_marker(dragged.id, cx)))
            // A line on the side the dragged marker would go; drawn over the
            // row, so that the rows don't move when it appears
            .relative()
            .children(drop_side.map(|side| div()
                .absolute()
                .left_0()
                .right_0()
                .h(px(2.0))
                .bg(theme.cursor)
                .map(|line| match side {
                    DropSide::Above => line.top_0(),
                    DropSide::Below => line.bottom_0(),
                })
            ))
            .on_mouse_down(MouseButton::Right, cx.listener(move |this, evt: &MouseDownEvent, window, cx| {
                this.open_marker_menu(entry, evt.position, window, cx);
            }))
            .flex()
            .flex_row()
            .items_center()
            .gap_2()
            .px_2()
            .py_0p5()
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
    // Past the last marker, a dragged one goes last
    let past_last = (
        cx.listener(|this, evt: &DragMoveEvent<DraggedMarker>, _, cx| {
            if evt.bounds.contains(&evt.event.position) {
                this.drag_past_last_marker(evt.event.position, cx);
            }
        }),
        cx.listener(|this, dragged: &DraggedMarker, _, cx| this.drop_marker(dragged.id, cx)),
    );
    SidebarSection::new("markers", "Markers").grow(2.0)
        .decorate_rows(move |rows| rows.on_drag_move(past_last.0).on_drop(past_last.1)).scroll_handle(sidebar.markers_scroll.clone()).children(rows)
}
