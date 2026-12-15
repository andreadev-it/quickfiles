use std::cell::Cell;
use std::ops::Range;
use std::rc::Rc;
use std::time::Duration;
use gpui::{App, Context, EventEmitter, FocusHandle, Focusable, IntoElement, KeyDownEvent, Keystroke, MouseButton, MouseDownEvent, ParentElement, Pixels, ShapedLine, Render, SharedString, Styled, Task, Window, div, prelude::*, px, rems};
use crate::structs::ThemeExtension;
use crate::input::TEXT_INPUT_CONTEXT;

const WORD_SEPARATORS: &[char] = &[' ', ',', '.', '-', ':', '_'];
const BLINK_INTERVAL: Duration = Duration::from_millis(500);

pub struct TextChanged(pub String);

/// A key the input doesn't use itself, like enter, escape, tab, the up and
/// down arrows or most keys with ctrl: what it means is up to its owner.
/// The keymap leaves text inputs alone, so this is the only way such keys
/// reach anything; they don't bubble up to the elements around.
pub struct KeyNotUsed(pub Keystroke);

/// A single line of editable text, for searches and renames.
pub struct TextInput {
    text: String,
    /// Byte offset, always on a char boundary
    cursor: usize,
    /// Where the selection started; the selection goes from here to the cursor
    anchor: usize,
    cursor_visible: bool,
    blink: Task<()>,
    // Where the text starts on screen, known only after it is laid out
    text_left: Rc<Cell<Pixels>>,
    // Shaped in render: outside of it the window's text style is not the inherited one
    shaped: Option<ShapedLine>,
    focus_handle: FocusHandle,
}

impl EventEmitter<TextChanged> for TextInput {}
impl EventEmitter<KeyNotUsed> for TextInput {}

impl TextInput {
    pub fn new(text: impl Into<String>, cx: &mut Context<Self>) -> Self {
        let text = text.into();
        Self {
            cursor: text.len(),
            anchor: text.len(),
            text,
            cursor_visible: true,
            blink: start_blink(cx),
            text_left: Rc::default(),
            shaped: None,
            focus_handle: cx.focus_handle(),
        }
    }

    pub fn text(&self) -> &str {
        &self.text
    }

    pub fn set_text(&mut self, text: impl Into<String>, cx: &mut Context<Self>) {
        self.text = text.into();
        self.cursor = self.text.len();
        self.anchor = self.cursor;
        cx.emit(TextChanged(self.text.clone()));
        cx.notify();
    }

    /// Selects `range`, leaving the cursor at its end.
    pub fn select(&mut self, range: Range<usize>, cx: &mut Context<Self>) {
        if !self.text.is_char_boundary(range.start) || !self.text.is_char_boundary(range.end) {
            return;
        }
        self.anchor = range.start;
        self.cursor = range.end;
        cx.notify();
    }

    fn key_down(&mut self, event: &KeyDownEvent, _: &mut Window, cx: &mut Context<Self>) {
        if !self.edit(&event.keystroke, cx) {
            cx.emit(KeyNotUsed(event.keystroke.clone()));
            cx.stop_propagation();
            return;
        }
        // The cursor stays visible while typing
        self.cursor_visible = true;
        self.blink = start_blink(cx);
        cx.stop_propagation();
        cx.notify();
    }

    /// Edits the text or moves the cursor as `keystroke` says; false when the
    /// input doesn't use it.
    fn edit(&mut self, keystroke: &Keystroke, cx: &mut Context<Self>) -> bool {
        let modifiers = &keystroke.modifiers;
        if modifiers.alt || modifiers.platform || modifiers.function {
            return false;
        }
        let by_word = modifiers.control;
        let extend = modifiers.shift;
        let selection = self.selection();
        match keystroke.key.as_str() {
            key @ ("left" | "right" | "home" | "end") => {
                let target = match key {
                    "home" => 0,
                    "end" => self.text.len(),
                    "left" if by_word => self.prev_word(),
                    "right" if by_word => self.next_word(),
                    // Moving without shift leaves the selection from its side
                    "left" if !extend && !selection.is_empty() => selection.start,
                    "right" if !extend && !selection.is_empty() => selection.end,
                    "left" => self.prev_char(),
                    _ => self.next_char(),
                };
                self.cursor = target;
                if !extend {
                    self.anchor = target;
                }
            }
            // Shift-delete is left to the owner, like the pickers' keys to remove an item
            "delete" if extend => return false,
            "backspace" | "delete" if !selection.is_empty() => self.replace(selection, "", cx),
            "backspace" => {
                let start = if by_word { self.prev_word() } else { self.prev_char() };
                self.replace(start..self.cursor, "", cx);
            }
            "delete" => {
                let end = if by_word { self.next_word() } else { self.next_char() };
                self.replace(self.cursor..end, "", cx);
            }
            "a" if by_word => {
                self.anchor = 0;
                self.cursor = self.text.len();
            }
            _ if by_word => return false,
            _ => match &keystroke.key_char {
                Some(typed) if !typed.chars().any(char::is_control) => self.replace(selection, typed, cx),
                _ => return false,
            },
        }
        true
    }

    fn mouse_down(&mut self, event: &MouseDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(shaped) = &self.shaped {
            let x = event.position.x - self.text_left.get();
            // The glyphs start on char boundaries
            self.cursor = shaped.closest_index_for_x(x);
            self.anchor = self.cursor;
        }
        self.cursor_visible = true;
        self.blink = start_blink(cx);
        window.focus(&self.focus_handle, cx);
        cx.notify();
    }

    fn shape(&self, window: &Window) -> ShapedLine {
        let text_style = window.text_style();
        let font_size = text_style.font_size.to_pixels(window.rem_size());
        let run = text_style.to_run(self.text.len());
        window.text_system().shape_line(self.text.clone().into(), font_size, &[run], None)
    }

    fn selection(&self) -> Range<usize> {
        self.cursor.min(self.anchor)..self.cursor.max(self.anchor)
    }

    /// Replaces `range` with `text`, leaving the cursor after it.
    fn replace(&mut self, range: Range<usize>, text: &str, cx: &mut Context<Self>) {
        self.cursor = range.start + text.len();
        self.anchor = self.cursor;
        if range.is_empty() && text.is_empty() {
            return;
        }
        self.text.replace_range(range, text);
        cx.emit(TextChanged(self.text.clone()));
    }

    fn prev_char(&self) -> usize {
        self.text[..self.cursor].char_indices().next_back().map_or(0, |(i, _)| i)
    }

    fn next_char(&self) -> usize {
        self.text[self.cursor..].chars().next().map_or(self.cursor, |c| self.cursor + c.len_utf8())
    }

    /// Start of the word before the cursor, skipping the separators in between.
    fn prev_word(&self) -> usize {
        let before = self.text[..self.cursor].trim_end_matches(WORD_SEPARATORS);
        before.rfind(WORD_SEPARATORS).map_or(0, |i| i + 1)
    }

    /// End of the word after the cursor, skipping the separators in between.
    fn next_word(&self) -> usize {
        let after = &self.text[self.cursor..];
        let word = after.trim_start_matches(WORD_SEPARATORS);
        let word_start = self.text.len() - word.len();
        word.find(WORD_SEPARATORS).map_or(self.text.len(), |i| word_start + i)
    }
}

fn start_blink(cx: &mut Context<TextInput>) -> Task<()> {
    cx.spawn(async move |input, cx| loop {
        cx.background_executor().timer(BLINK_INTERVAL).await;
        let updated = input.update(cx, |input, cx| {
            input.cursor_visible = !input.cursor_visible;
            cx.notify();
        });
        if updated.is_err() {
            break;
        }
    })
}

impl Focusable for TextInput {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus_handle.clone()
    }
}

impl Render for TextInput {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = *cx.theme();
        let show_cursor = self.cursor_visible && self.focus_handle.is_focused(window);
        // The cursor is drawn over the text, so it doesn't move the letters
        let shaped = self.shape(window);
        let cursor_x = shaped.x_for_index(self.cursor);
        let selection = self.selection();
        let selection_x = shaped.x_for_index(selection.start)..shaped.x_for_index(selection.end);
        self.shaped = Some(shaped);
        let line_height = window.line_height();
        let cursor_height = rems(0.8).to_pixels(window.rem_size());

        div()
            .key_context(TEXT_INPUT_CONTEXT)
            .track_focus(&self.focus_handle)
            .on_key_down(cx.listener(Self::key_down))
            .on_mouse_down(MouseButton::Left, cx.listener(Self::mouse_down))
            .px_1()
            .bg(theme.panel_background)
            .border_1()
            .border_color(theme.border)
            .on_children_prepainted({
                let text_left = self.text_left.clone();
                move |bounds, _, _| {
                    if let Some(text) = bounds.first() {
                        text_left.set(text.left());
                    }
                }
            })
            .child(
                div()
                    .relative()
                    .min_h(line_height)
                    .when(!selection.is_empty(), |el| el.child(
                        div()
                            .absolute()
                            .left(selection_x.start)
                            .w(selection_x.end - selection_x.start)
                            .h(line_height)
                            .bg(theme.selected_background)
                    ))
                    .child(SharedString::from(self.text.clone()))
                    .when(show_cursor, |el| el.child(
                        div()
                            .absolute()
                            .left(cursor_x - px(1.))
                            .top((line_height - cursor_height) / 2.)
                            .w(px(2.))
                            .h(cursor_height)
                            .bg(theme.cursor)
                    ))
            )
    }
}
