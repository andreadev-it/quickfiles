use gpui::{Context, Entity, InteractiveElement, IntoElement, MouseButton, ParentElement, Render, Styled, Window, div};

use quickfiles_core::config::Config;
use quickfiles_core::devices::{Device, DeviceKind};
use crate::colors;
use crate::components::{Icon, KeyHint, ProgressBar, SidebarSection};
use crate::features::devices::{device_key, navigate_to_device};
use crate::input::{self, InputState, Operator};
use crate::structs::StateExtension;

pub struct DevicesPanel {
    devices: Entity<Vec<Device>>,
    input_state: Entity<InputState>,
    config: Entity<Config>,
}

impl DevicesPanel {
    pub fn new(cx: &mut Context<Self>) -> Self {
        let devices = cx.state().devices.clone();
        cx.observe(&devices, |_, _, cx| cx.notify()).detach();
        // To show the digits while a marker is being chosen
        let input_state = input::input_state(cx);
        cx.observe(&input_state, |_, _, cx| cx.notify()).detach();
        let config = cx.state().config.clone();
        cx.observe(&config, |_, _, cx| cx.notify()).detach();
        Self { devices, input_state, config }
    }
}

impl Render for DevicesPanel {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        // Devices are chosen with the marker keys, so the hints follow the markers
        let show_hints = self.config.read(cx).markers.always_show_hints || matches!(
            self.input_state.read(cx).pending_operator(),
            Some(Operator::GoToMarker)
        );
        let rows = self.devices.read(cx).iter().enumerate().map(|(index, device)| {
            div()
                // Hover needs an id: GPUI keeps the hover state per element id
                .id(("device", index))
                .hover(|div| div.bg(colors::BACKGROUND_ACTIVE))
                .on_mouse_down(MouseButton::Left, move |_, _, cx| navigate_to_device(index, cx))
                .flex()
                .flex_col()
                .gap_0p5()
                .px_2()
                .py_0p5()
                .child(
                    div()
                        .flex()
                        .flex_row()
                        .items_center()
                        .gap_2()
                        .child(Icon::new(device_icon(device.kind).to_string(), colors::TEXT))
                        .child(
                            div()
                                .flex_grow_1()
                                .overflow_hidden()
                                .whitespace_nowrap()
                                .text_ellipsis_start()
                                .child(device.name.clone())
                        )
                        .children(device_key(index).map(|key| KeyHint::new(key.to_string(), show_hints)))
                )
                .child(ProgressBar::new(used_percent(device)))
        }).collect::<Vec<_>>();

        SidebarSection::new("Devices").children(rows)
    }
}

fn device_icon(kind: DeviceKind) -> &'static str {
    match kind {
        DeviceKind::Root => "desktop-tower",
        DeviceKind::HardDrive => "hard-drives",
        DeviceKind::Disc => "disc",
        DeviceKind::Usb => "usb",
        DeviceKind::Unknown => "question-mark",
    }
}

fn used_percent(device: &Device) -> f32 {
    // A device that reports no size, like some network shares, shows an empty bar
    match device.total {
        0 => 0.0,
        total => total.saturating_sub(device.available) as f32 / total as f32 * 100.0,
    }
}
