//! A menu opened with the right click. Each entry is an action, run on the
//! element the menu was opened from, as if its keys were pressed there: the
//! menu only offers what the keyboard can already do, and shows its keys.

use gpui::{Action, App, AppContext, Context, EventEmitter, FocusHandle, Focusable, ParentElement, Pixels, Point, Render, SharedString, Styled, Window, actions, div, prelude::*, px};
use crate::components::{AppRoot, ModalDismissed, secondary_text};
use crate::input::keys_for_action;
use crate::structs::ThemeExtension;

const KEY_CONTEXT: &str = "ContextMenu";
const MIN_WIDTH: f32 = 160.0;

actions!(context_menu, [
    /// Moves to the next entry
    SelectNext,
    /// Moves to the previous entry
    SelectPrev,
    /// Runs the entry under the cursor
    Confirm,
    /// Closes the menu
    Dismiss,
]);

struct Entry {
    label: SharedString,
    action: Box<dyn Action>,
    /// The keys that run the action where the menu was opened
    keys: Option<String>,
}

pub struct ContextMenu {
    entries: Vec<Entry>,
    /// Where the actions run
    target: FocusHandle,
    /// The entry the keyboard or the mouse is on; none at first
    selected: Option<usize>,
    focus_handle: FocusHandle,
}

impl EventEmitter<ModalDismissed> for ContextMenu {}

impl ContextMenu {
    fn run(&mut self, index: usize, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(entry) = self.entries.get(index) {
            self.target.dispatch_action(entry.action.as_ref(), window, cx);
        }
        cx.emit(ModalDismissed);
    }

    /// Moves the selection by `offset`, staying within the entries; from no
    /// selection, down goes to the first entry and up to the last.
    fn select_by_offset(&mut self, offset: isize, cx: &mut Context<Self>) {
        let Some(last) = self.entries.len().checked_sub(1) else { return };
        self.selected = Some(match self.selected {
            Some(index) => index.saturating_add_signed(offset).min(last),
            None if offset > 0 => 0,
            None => last,
        });
        cx.notify();
    }

    fn confirm(&mut self, _: &Confirm, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(index) = self.selected {
            self.run(index, window, cx);
        }
    }
}

impl Focusable for ContextMenu {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus_handle.clone()
    }
}

impl Render for ContextMenu {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = *cx.theme();
        let rows = self.entries.iter().enumerate().map(|(index, entry)| {
            div()
                .id(("context-menu-entry", index))
                .when(self.selected == Some(index), |row| row.bg(theme.hover_background))
                .on_hover(cx.listener(move |this, hovered: &bool, _, cx| {
                    if *hovered {
                        this.selected = Some(index);
                        cx.notify();
                    }
                }))
                .on_click(cx.listener(move |this, _, window, cx| this.run(index, window, cx)))
                .flex()
                .flex_row()
                .items_center()
                .justify_between()
                .gap_4()
                .px_2()
                .py_1()
                .whitespace_nowrap()
                .child(entry.label.clone())
                .children(entry.keys.clone().map(|keys| secondary_text(&theme).child(keys)))
        }).collect::<Vec<_>>();

        div()
            .track_focus(&self.focus_handle)
            .key_context(KEY_CONTEXT)
            .on_action(cx.listener(|this, _: &SelectNext, _, cx| this.select_by_offset(1, cx)))
            .on_action(cx.listener(|this, _: &SelectPrev, _, cx| this.select_by_offset(-1, cx)))
            .on_action(cx.listener(Self::confirm))
            .on_action(cx.listener(|_, _: &Dismiss, _, cx| cx.emit(ModalDismissed)))
            .min_w(px(MIN_WIDTH))
            .flex()
            .flex_col()
            // The entries touch the borders: their background is clipped at the corners
            .overflow_hidden()
            .bg(theme.background)
            .border_1()
            .border_color(theme.border)
            .rounded_md()
            .shadow_lg()
            .children(rows)
    }
}

/// Opens at `position` a menu of `entries`, a label and an action each, whose
/// actions run on `target`, which takes the focus and gets it back when the
/// menu closes. No entries, no menu.
pub fn show_context_menu(
    entries: Vec<(SharedString, Box<dyn Action>)>,
    target: &FocusHandle,
    position: Point<Pixels>,
    window: &mut Window,
    cx: &mut App,
) {
    if entries.is_empty() {
        return;
    }
    // Focused first, so that the keys shown are those bound where the actions run
    window.focus(target, cx);
    let entries = entries.into_iter().map(|(label, action)| Entry {
        keys: keys_for_action(action.name(), window, cx),
        label,
        action,
    }).collect();
    let target = target.clone();
    let menu = cx.new(|cx| ContextMenu { entries, target, selected: None, focus_handle: cx.focus_handle() });
    // Deferred, so that it works also while AppRoot itself is being updated
    window.defer(cx, move |window, cx| {
        let Some(Some(app_root)) = window.root::<AppRoot>() else {
            log::error!("The context menu can't be shown: the window has no AppRoot");
            return;
        };
        app_root.update(cx, |app_root, cx| app_root.show_context_menu(menu, position, window, cx));
    });
}
