//! A modal listing the default key bindings.

use gpui::{App, Context, Div, EventEmitter, FocusHandle, Focusable, FontWeight, KeyDownEvent, ParentElement, Pixels, Render, Styled, Window, div, prelude::*, px, size};
use crate::components::{KeyHint, ModalDismissed, button};
use crate::features::help::{HELP_SECTIONS, HelpSection};
use crate::structs::ThemeExtension;

const KEY_CONTEXT: &str = "HelpDialog";
/// Share of the window the dialog takes, and below `SMALL_WINDOW` the larger one
const WINDOW_SHARE: f32 = 0.8;
const SMALL_WINDOW_SHARE: f32 = 0.95;
const SMALL_WINDOW: Pixels = px(200.0);
const MAX_COLUMNS: usize = 3;
const MIN_COLUMN_WIDTH: Pixels = px(280.0);
/// Fits the key hints, borders included
const ROW_HEIGHT: Pixels = px(22.0);

pub struct HelpDialog {
    focus_handle: FocusHandle,
}

impl EventEmitter<ModalDismissed> for HelpDialog {}

impl HelpDialog {
    pub fn new(cx: &mut Context<Self>) -> Self {
        Self { focus_handle: cx.focus_handle() }
    }

    fn key_down(&mut self, event: &KeyDownEvent, _: &mut Window, cx: &mut Context<Self>) {
        let keystroke = &event.keystroke;
        if keystroke.key == "escape" || matches!(keystroke.key_char.as_deref(), Some("?" | "q")) {
            cx.emit(ModalDismissed);
            cx.stop_propagation();
        }
    }
}

impl Focusable for HelpDialog {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus_handle.clone()
    }
}

impl Render for HelpDialog {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = *cx.theme();
        let viewport = window.viewport_size();
        let dialog_size = size(share_of(viewport.width), share_of(viewport.height));
        let columns = ((dialog_size.width / MIN_COLUMN_WIDTH) as usize).clamp(1, MAX_COLUMNS);

        div()
            .track_focus(&self.focus_handle)
            .key_context(KEY_CONTEXT)
            .on_key_down(cx.listener(Self::key_down))
            .w(dialog_size.width)
            .h(dialog_size.height)
            .flex()
            .flex_col()
            .bg(theme.background)
            .border_1()
            .border_color(theme.border)
            .rounded_md()
            .shadow_lg()
            .child(
                div()
                    .flex()
                    .flex_row()
                    .flex_none()
                    .items_center()
                    .justify_between()
                    .px_3()
                    .py_2()
                    .border_b_1()
                    .border_color(theme.border)
                    .child(div().font_weight(FontWeight::BOLD).child("Keyboard shortcuts"))
                    .child(
                        button("help-dialog-close")
                            .icon("x")
                            .on_click(cx.listener(|_, _, _, cx| cx.emit(ModalDismissed)))
                    )
            )
            .child(
                div()
                    .id("help-dialog-sections")
                    .flex_1()
                    .min_h_0()
                    .overflow_y_scroll()
                    .flex()
                    .flex_col()
                    .gap_4()
                    .p_3()
                    .children(HELP_SECTIONS.iter().map(|section| help_section(section, columns, cx)))
            )
    }
}

fn share_of(length: Pixels) -> Pixels {
    let share = if length < SMALL_WINDOW { SMALL_WINDOW_SHARE } else { WINDOW_SHARE };
    length * share
}

/// Each column has its keys on the left, as wide as the widest, and the
/// descriptions on the right: kept on the same rows by the fixed `ROW_HEIGHT`.
fn help_section(section: &HelpSection, columns: usize, cx: &App) -> impl IntoElement {
    let theme = *cx.theme();
    let rows = section.bindings.len().div_ceil(columns).max(1);
    let chunks: Vec<_> = section.bindings.chunks(rows).collect();
    div()
        .flex()
        .flex_col()
        .gap_1()
        .child(div().font_weight(FontWeight::BOLD).text_color(theme.text_muted).child(section.title))
        .child(
            div()
                .flex()
                .flex_row()
                .gap_4()
                // The columns left empty keep the others as wide as in the other sections
                .children((0..columns).map(|column| {
                    let bindings = chunks.get(column).copied().unwrap_or_default();
                    div()
                        .flex()
                        .flex_row()
                        .flex_1()
                        .min_w_0()
                        .gap_1p5()
                        .child(
                            div()
                                .flex()
                                .flex_col()
                                .flex_none()
                                .gap_1()
                                .children(bindings.iter().map(|(keys, _)| {
                                    help_row().gap_1().children(keys.iter().map(|key| KeyHint::new(*key, true)))
                                }))
                        )
                        .child(
                            div()
                                .flex()
                                .flex_col()
                                .flex_1()
                                .min_w_0()
                                .gap_1()
                                .children(bindings.iter().map(|(_, description)| {
                                    help_row().child(div().min_w_0().truncate().child(*description))
                                }))
                        )
                }))
        )
}

fn help_row() -> Div {
    div().flex().flex_row().items_center().h(ROW_HEIGHT)
}
