use gpui::{AppContext, Context, Entity, IntoElement, ParentElement, Render, Styled, Window, div, px};

use crate::structs::ThemeExtension;
use crate::components::{DevicesPanel, MarkersPanel};

pub struct Sidebar {
    markers_panel: Entity<MarkersPanel>,
    devices_panel: Entity<DevicesPanel>,
}

impl Sidebar {
    pub fn new(cx: &mut Context<Self>) -> Self {
        Self {
            markers_panel: cx.new(MarkersPanel::new),
            devices_panel: cx.new(DevicesPanel::new),
        }
    }

    pub fn markers_panel(&self) -> &Entity<MarkersPanel> {
        &self.markers_panel
    }
}

impl Render for Sidebar {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = *cx.theme();
        div()
            .max_w(px(200.0))
            .flex_none()
            .overflow_hidden()
            .border_x_1()
            .border_t_1()
            .border_color(theme.border)
            .child(self.markers_panel.clone())
            .child(self.devices_panel.clone())
    }
}
