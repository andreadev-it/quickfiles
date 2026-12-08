use gpui::{Context, InteractiveElement, MouseButton, MouseDownEvent, ParentElement, StatefulInteractiveElement, Styled, Window, div, prelude::FluentBuilder};

use quickfiles_core::devices::Device;
use crate::structs::ThemeExtension;
use crate::components::{KeyHint, ProgressBar, Sidebar, SidebarEntry, SidebarSection, device_tooltip, icon};
use crate::features::devices::{device_icon, device_key};
use crate::input::Operator;

/// The disks of the sidebar, with how full they are.
pub fn devices_section(sidebar: &Sidebar, window: &mut Window, cx: &mut Context<Sidebar>) -> SidebarSection {
    let theme = *cx.theme();
    // Devices are chosen with the marker keys, so the hints follow the markers
    let show_hints = sidebar.config.read(cx).markers.always_show_hints || matches!(
        sidebar.input_state.read(cx).pending_operator(),
        Some(Operator::GoToMarker)
    );
    let rows = sidebar.devices.read(cx).iter().enumerate().map(|(index, device)| {
        let entry = SidebarEntry::Device(index);
        let mounted = device.mount_point.is_some();
        div()
            // Hover needs an id: GPUI keeps the hover state per element id
            .id(("device", index))
            .map(|row| match sidebar.shows_cursor_on(entry, window, cx) {
                true => row.bg(theme.hover_background),
                false => row.hover(|row| row.bg(theme.hover_background)),
            })
            .on_click(cx.listener(move |this, _, window, cx| this.open_entry(entry, window, cx)))
            .on_mouse_down(MouseButton::Right, cx.listener(move |this, evt: &MouseDownEvent, window, cx| {
                this.open_device_menu(index, evt.position, window, cx);
            }))
            // Opening a disk not mounted mounts it
            .when(!mounted, |row| row.text_color(theme.text_muted))
            .tooltip(device_tooltip(device.clone()))
            .flex()
            .flex_col()
            .gap_0p5()
            .px_2()
            .py_1()
            .child(
                div()
                    .flex()
                    .flex_row()
                    .items_center()
                    .gap_2()
                    .child(icon(device_icon(device.kind).to_string()))
                    .child(
                        div()
                            .flex_grow_1()
                            // Without it the text never shrinks below its own width, so the ellipsis never appears
                            .min_w_0()
                            .overflow_hidden()
                            .whitespace_nowrap()
                            .text_ellipsis()
                            .child(device.name.clone())
                    )
                    .children(device_key(index).map(|key| KeyHint::new(key.to_string(), show_hints)))
            )
            // How full a disk not mounted is can't be known
            .when(mounted, |row| row.child(ProgressBar::new(used_percent(device))))
    }).collect::<Vec<_>>();

    SidebarSection::new("devices", "Devices").children(rows)
}

fn used_percent(device: &Device) -> f32 {
    // A device that reports no size, like some network shares, shows an empty bar
    match device.total {
        0 => 0.0,
        total => total.saturating_sub(device.available) as f32 / total as f32 * 100.0,
    }
}
