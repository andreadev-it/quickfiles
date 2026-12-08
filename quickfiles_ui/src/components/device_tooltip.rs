use gpui::{AnyView, App, AppContext, Context, IntoElement, ParentElement, Render, Styled, Window, div, px};
use quickfiles_core::devices::Device;

use crate::components::{tooltip_box, unless_modal};
use crate::features::files::format_size;
use crate::structs::ThemeExtension;

/// How full a disk is and its file system, or, while not mounted, its size.
pub struct DeviceTooltip {
    entry: Device,
}

impl Render for DeviceTooltip {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = *cx.theme();
        let size = |bytes: u64| match self.entry.total {
            0 => "unknown".to_string(),
            _ => format_size(bytes),
        };
        let summary = match self.entry.mount_point {
            Some(_) => vec![
                ("Total", size(self.entry.total)),
                ("Available", size(self.entry.available)),
                ("Occupied", size(self.entry.total.saturating_sub(self.entry.available))),
                ("Filesystem", self.entry.filesystem.clone()),
            ],
            // Its free space is known only once mounted
            None => vec![
                ("Status", "Not mounted".to_string()),
                ("Size", size(self.entry.total)),
                ("Filesystem", self.entry.filesystem.clone()),
            ],
        };

        let details = summary.into_iter()
            .map(|(label, value)| div()
                .flex()
                .flex_row()
                .gap_2()
                .child(div().w(px(64.0)).text_color(theme.text_muted).child(label))
                .child(value)
            );
        
        tooltip_box(&theme)
            .flex()
            .flex_col()
            .gap_0p5()
            .children(details)
    }
}

/// The builder to pass to `.tooltip()`.
pub fn device_tooltip(entry: Device) -> impl Fn(&mut Window, &mut App) -> AnyView + 'static {
    move |window, cx| unless_modal(window, cx, |cx| cx.new(|_| DeviceTooltip { entry: entry.clone() }).into())
}
