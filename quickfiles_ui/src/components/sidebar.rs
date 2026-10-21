use gpui::{AppContext, Context, Entity, IntoElement, ParentElement, Render, Styled, Window, div, px};

use crate::colors;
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
}

impl Render for Sidebar {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .flex_basis(px(150.0))
            .border_x_1()
            .border_t_1()
            .border_color(colors::BORDER_COLOR)
            .child(self.markers_panel.clone())
            .child(self.devices_panel.clone())
    }
}
