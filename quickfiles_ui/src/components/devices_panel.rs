use gpui::{Context, Entity, InteractiveElement, IntoElement, MouseButton, ParentElement, Render, StatefulInteractiveElement, Styled, Window, div, prelude::FluentBuilder};

use quickfiles_core::config::Config;
use quickfiles_core::devices::Device;
use crate::structs::ThemeExtension;
use crate::components::{KeyHint, ProgressBar, SidebarSection, icon, text_tooltip};
use crate::features::devices::{device_icon, device_key, navigate_to_device};
use crate::features::files::format_size;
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
        let theme = *cx.theme();
        // Devices are chosen with the marker keys, so the hints follow the markers
        let show_hints = self.config.read(cx).markers.always_show_hints || matches!(
            self.input_state.read(cx).pending_operator(),
            Some(Operator::GoToMarker)
        );
        let rows = self.devices.read(cx).iter().enumerate().map(|(index, device)| {
            div()
                // Hover needs an id: GPUI keeps the hover state per element id
                .id(("device", index))
                .hover(|div| div.bg(theme.hover_background))
                .on_mouse_down(MouseButton::Left, move |_, _, cx| navigate_to_device(index, cx))
                .when_some(space_summary(device), |div, summary| div.tooltip(text_tooltip(summary)))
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
                .child(ProgressBar::new(used_percent(device)))
        }).collect::<Vec<_>>();

        SidebarSection::new("Devices").children(rows)
    }
}

/// None for a device that reports no size.
fn space_summary(device: &Device) -> Option<String> {
    (device.total > 0).then(|| format!(
        "{} used, {} free of {}",
        format_size(device.total.saturating_sub(device.available)),
        format_size(device.available),
        format_size(device.total),
    ))
}

fn used_percent(device: &Device) -> f32 {
    // A device that reports no size, like some network shares, shows an empty bar
    match device.total {
        0 => 0.0,
        total => total.saturating_sub(device.available) as f32 / total as f32 * 100.0,
    }
}
