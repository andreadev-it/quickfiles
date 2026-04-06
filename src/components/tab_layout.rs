use crate::{colors, components::{tab_path::TabPath, Tab}};
use gpui::{div, prelude::*, px, App, Entity, FocusHandle, Focusable, ParentElement, StatefulInteractiveElement, Styled};

pub struct TabLayout {
    pub tab: Entity<Tab>,
    pub tab_path: Entity<TabPath>,
    pub focus_handle: FocusHandle
}

impl TabLayout {
    pub fn new(tab: Entity<Tab>, cx: &mut Context<Self>) -> Self {
        let pathb = tab.read(cx).path.clone();

        Self {
            tab: tab,
            tab_path: cx.new(|cx| TabPath::new(pathb)),
            focus_handle: cx.focus_handle(),
        }
    }
}

impl Focusable for TabLayout {
    fn focus_handle(&self, _: &App) -> gpui::FocusHandle {
        self.focus_handle.clone()
    }
}

impl Render for TabLayout {
    fn render(&mut self, window: &mut gpui::Window, cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .flex()
            .flex_col()
            .flex_grow()
            .child(
                self.tab_path.clone()
            )
            .child(
                div()
                    .id("element-list")
                    .flex()
                    .flex_col()
                    .flex_grow()
                    .flex_basis(px(0.0))
                    .overflow_y_scroll()
                    .track_focus(&self.focus_handle(cx))
                    .child("1. test\n2. test\n3. test\n4. test\n5. test\n6. test\n7. test\n8. test\n9. test\n10. test\n11. test\n12. test\n13. test\n")
            )
            .child(
                div()
                    .bg(colors::BACKGROUND_ALT)
                    .child("Dati elementi qui")
            )
    }
}
