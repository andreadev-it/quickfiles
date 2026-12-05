//! The file operations running, listed above the status bar.

use gpui::{App, Context, Entity, EventEmitter, FocusHandle, Focusable, InteractiveElement, IntoElement, KeyDownEvent, ParentElement, Render, Styled, Subscription, Window, div, px};
use quickfiles_core::protocol::JobStatus;
use crate::components::{ProgressBar, icon, tooltip_box};
use crate::daemon;
use crate::features::operations::{job_subject, job_verb, jobs_percent};
use crate::structs::ThemeExtension;

const KEY_CONTEXT: &str = "OperationsPopup";
const POPUP_WIDTH: f32 = 300.0;

/// The popup is done: whoever shows it closes it.
pub struct OperationsDismissed;

/// The operations of the daemon, from every window, each with its progress.
/// Focused while open, it closes with Escape or `q`, or when the focus leaves it.
pub struct OperationsPopup {
    focus_handle: FocusHandle,
    jobs: Entity<Vec<JobStatus>>,
    _focus_out: Subscription,
}

impl EventEmitter<OperationsDismissed> for OperationsPopup {}

impl OperationsPopup {
    pub fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let jobs = daemon::jobs(cx);
        cx.observe(&jobs, |_, _, cx| cx.notify()).detach();
        let focus_handle = cx.focus_handle();
        // Unfocused, like behind a modal, it would no longer hear its keys
        let _focus_out = cx.on_focus_out(&focus_handle, window, |_, _, _, cx| cx.emit(OperationsDismissed));
        Self { focus_handle, jobs, _focus_out }
    }

    fn key_down(&mut self, event: &KeyDownEvent, _: &mut Window, cx: &mut Context<Self>) {
        let keystroke = &event.keystroke;
        if keystroke.key == "escape" || keystroke.key_char.as_deref() == Some("q") {
            cx.emit(OperationsDismissed);
            cx.stop_propagation();
        }
    }
}

impl Focusable for OperationsPopup {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus_handle.clone()
    }
}

impl Render for OperationsPopup {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = *cx.theme();
        let jobs = self.jobs.read(cx);
        let empty = jobs.is_empty().then(|| {
            div()
                .flex()
                .flex_row()
                .items_center()
                .gap_2()
                .text_color(theme.text_muted)
                .child(icon("info").color(theme.text_muted))
                .child("No operations running right now")
        });
        let rows = jobs.iter().map(|job| {
            div()
                .flex()
                .flex_col()
                .gap_1()
                .child(
                    div()
                        .flex()
                        .flex_row()
                        .justify_between()
                        .gap_2()
                        .child(job_verb(job))
                        .child(div().text_color(theme.text_muted).child(format!("{} of {}", job.done, job.total)))
                )
                .child(div().text_color(theme.text_muted).truncate().child(job_subject(job)))
                .child(ProgressBar::new(jobs_percent(std::slice::from_ref(job))))
        });
        tooltip_box(&theme)
            .track_focus(&self.focus_handle)
            .key_context(KEY_CONTEXT)
            .on_key_down(cx.listener(Self::key_down))
            .w(px(POPUP_WIDTH))
            .py_2()
            .flex()
            .flex_col()
            .gap_3()
            .children(empty)
            .children(rows)
    }
}
