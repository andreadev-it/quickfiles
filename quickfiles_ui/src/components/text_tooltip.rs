use gpui::{AnyView, App, AppContext, Context, Div, Empty, IntoElement, ParentElement, Render, SharedString, Styled, Window, div, px};

use crate::components::AppRoot;
use crate::structs::{Theme, ThemeExtension};

/// A line of text shown on hover, like the HTML title attribute.
pub struct TextTooltip {
    text: SharedString,
}

impl Render for TextTooltip {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        tooltip_box(cx.theme())
            .whitespace_nowrap()
            .child(self.text.clone())
    }
}

/// The builder to pass to `.tooltip()`.
pub fn text_tooltip(text: impl Into<SharedString>) -> impl Fn(&mut Window, &mut App) -> AnyView + 'static {
    let text = text.into();
    move |window, cx| unless_modal(window, cx, |cx| cx.new(|_| TextTooltip { text: text.clone() }).into())
}

/// Shows nothing in place of a tooltip.
struct NoTooltip;

impl Render for NoTooltip {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        Empty
    }
}

/// The tooltip `build` makes, or none while a modal is open: GPUI shows a
/// tooltip once the mouse has rested long enough, even if a menu opened
/// meanwhile under it.
pub fn unless_modal(window: &Window, cx: &mut App, build: impl FnOnce(&mut App) -> AnyView) -> AnyView {
    let modal_open = window.root::<AppRoot>().flatten().is_some_and(|root| root.read(cx).has_modal());
    if modal_open { cx.new(|_| NoTooltip).into() } else { build(cx) }
}

/// The frame shared by every tooltip.
pub fn tooltip_box(theme: &Theme) -> Div {
    div()
        .px_2()
        .py_0p5()
        .bg(theme.panel_background)
        .rounded_sm()
        .border_1()
        .border_color(theme.border)
        .shadow_md()
        // Tooltips are drawn outside AppRoot, so they don't inherit its text color
        .text_color(theme.text)
        .text_size(px(12.0))
}
