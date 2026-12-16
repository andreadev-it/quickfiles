//! A generic fuzzy picker: a query field over a list of items, filtered and
//! sorted as the user types, from which one is chosen with Enter or a click.
//!
//! The picker owns what every picker shares: the query, the fuzzy matching
//! (on a background thread), the current row, the keyboard and the layout.
//! What changes from one picker to another goes in its `PickerDelegate`:
//! the kind of items, the text they are matched by, how a row looks, what
//! choosing an item does and what else can be done to it. The items are added with `add_items`, also
//! a few at a time while they keep arriving (like the files a daemon is
//! still looking for): the matches follow them, and the search works meanwhile.

use std::ops::Range;
use std::sync::Arc;
use gpui::{Action, AnyElement, App, AppContext, Context, Div, Entity, EventEmitter, FocusHandle, Focusable, FontWeight, HighlightStyle, ParentElement, Render, ScrollStrategy, SharedString, StyledText, Task, UniformListScrollHandle, Window, actions, div, prelude::*, px, uniform_list};
use crate::structs::{Theme, ThemeExtension};
use crate::components::{KeyHint, KeyNotUsed, ModalDismissed, TextChanged, TextInput, spinner};
use crate::features::fuzzy::{FuzzyMatch, FuzzyResults, MatchOn, Utf32String, find_matches};
use crate::input::{self, keys_for_action};

pub const KEY_CONTEXT: &str = "Picker";

actions!(picker, [
    /// Moves the cursor to the next result
    SelectNext,
    /// Moves the cursor to the previous result
    SelectPrev,
    /// Moves the cursor a page of results forward
    SelectNextPage,
    /// Moves the cursor a page of results back
    SelectPrevPage,
    /// Chooses the result under the cursor
    Confirm,
    /// Closes the picker without choosing
    Dismiss,
]);

/// Rows kept after matching: nobody scrolls further, and fewer rows match faster.
const MAX_SHOWN: usize = 1000;
/// Rows skipped by page up and page down.
const PAGE_ROWS: usize = 10;
const WIDTH: f32 = 560.0;
/// Rows have a fixed height, so the list can be as tall as its rows, up to `MAX_LIST_ROWS`.
const ROW_HEIGHT: f32 = 22.0;
const MAX_LIST_ROWS: usize = 15;

/// What a picker is about. The picker calls it to match, show and choose its items.
pub trait PickerDelegate: Sized + 'static {
    type Item: 'static;

    /// Shown before the query, like "Files".
    fn title(&self) -> SharedString;

    /// The text the query is matched against.
    fn match_text(&self, item: &Self::Item) -> String;

    /// How the query is matched against `match_text`.
    fn match_on(&self) -> MatchOn {
        MatchOn::Text
    }

    /// The order of the matches.
    fn order_strategy(&self) -> OrderStrategy {
        OrderStrategy::BestMatch
    }

    /// Its own key context, inside "Picker", where its `actions` are bound.
    fn key_context(&self) -> Option<&'static str> {
        None
    }

    /// What can be done to the item under the cursor besides choosing it,
    /// shown under the list with their keys.
    fn actions(&self) -> Vec<PickerAction<Self>> {
        Vec::new()
    }

    /// The content of a row. `item_match.positions` are the indices of the
    /// characters of `match_text` that matched, to highlight them (see
    /// `highlighted_text`). The picker draws the row's background itself.
    fn render_item(&self, item: &Self::Item, item_match: &FuzzyMatch, selected: bool, window: &mut Window, cx: &mut App) -> AnyElement;

    /// The user chose `item`. The picker is dismissed right after.
    fn confirm(&mut self, item: &Self::Item, window: &mut Window, cx: &mut App);
}

/// The order of the matches.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OrderStrategy {
    /// The best match first; with nothing typed, the shortest texts first
    BestMatch,
    /// The order the items were added in until something is typed, then the best match first
    PreserveWhenUnfiltered,
    /// Always the order the items were added in: the query only filters them
    Preserve,
}

/// An action of a picker on the item under the cursor, like forgetting it.
pub struct PickerAction<D: PickerDelegate> {
    /// Shown with its keys under the list
    pub label: &'static str,
    /// Bound in the delegate's key context
    pub action: Box<dyn Action>,
    pub run: fn(&mut D, &D::Item, &mut Window, &mut App) -> AfterAction,
}

/// What the picker does after one of its actions.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AfterAction {
    /// It closes, as after choosing an item
    Close,
    /// The item leaves the list, and the picker stays open
    RemoveItem,
    /// Nothing changes
    Stay,
}

pub struct Picker<D: PickerDelegate> {
    delegate: D,
    query: Entity<TextInput>,
    items: Vec<D::Item>,
    /// The items' texts, one chunk for each `add_items`, shared with the
    /// thread that matches them: adding items doesn't copy the previous ones
    haystacks: Vec<Arc<Vec<Utf32String>>>,
    results: FuzzyResults,
    /// Row of `results.matches` under the cursor
    selected: usize,
    /// More items are coming
    loading: bool,
    error: Option<SharedString>,
    /// Shown under the list, like a warning that some items are missing
    note: Option<SharedString>,
    scroll_handle: UniformListScrollHandle,
    /// The match running, if any; dropping it drops a match no longer needed
    matching: Option<Task<()>>,
    /// Items arrived during the running match: match again when it ends
    match_again: bool,
    /// The query changed since the last match shown: the cursor goes back to the top
    reset_cursor: bool,
}

impl<D: PickerDelegate> EventEmitter<ModalDismissed> for Picker<D> {}

impl<D: PickerDelegate> Picker<D> {
    /// A picker still waiting for its items, shown as loading until `finish_loading`.
    pub fn new(delegate: D, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let query = cx.new(|cx| TextInput::new("", cx));
        cx.subscribe(&query, |this, _, _: &TextChanged, cx| this.update_matches(true, cx)).detach();
        // The query has the focus: the picker's keys are those it doesn't use
        cx.subscribe_in(&query, window, |_, _, KeyNotUsed(keystroke), window, cx| {
            input::dispatch_key(keystroke, window, cx);
        }).detach();
        Self {
            delegate,
            query,
            items: Vec::new(),
            haystacks: Vec::new(),
            results: FuzzyResults::default(),
            selected: 0,
            loading: true,
            error: None,
            note: None,
            scroll_handle: UniformListScrollHandle::new(),
            matching: None,
            match_again: false,
            reset_cursor: true,
        }
    }

    /// A picker whose items are all known at once.
    pub fn with_items(delegate: D, items: Vec<D::Item>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let mut picker = Self::new(delegate, window, cx);
        picker.add_items(items, cx);
        picker.finish_loading(cx);
        picker
    }

    pub fn delegate(&self) -> &D {
        &self.delegate
    }

    /// To change what the rows show, notifying the picker after.
    pub fn delegate_mut(&mut self) -> &mut D {
        &mut self.delegate
    }

    /// Adds items, matching them against the query typed so far.
    pub fn add_items(&mut self, items: Vec<D::Item>, cx: &mut Context<Self>) {
        if items.is_empty() {
            return;
        }
        let texts = items.iter().map(|item| Utf32String::from(self.delegate.match_text(item))).collect();
        self.haystacks.push(Arc::new(texts));
        self.items.extend(items);
        self.update_matches(false, cx);
    }

    /// No more items are coming.
    pub fn finish_loading(&mut self, cx: &mut Context<Self>) {
        self.loading = false;
        cx.notify();
    }

    /// Shows `message` in place of the items, which stop coming.
    pub fn set_error(&mut self, message: impl Into<SharedString>, cx: &mut Context<Self>) {
        self.error = Some(message.into());
        self.loading = false;
        cx.notify();
    }

    pub fn set_note(&mut self, note: Option<SharedString>, cx: &mut Context<Self>) {
        self.note = note;
        cx.notify();
    }

    /// Matches the items again. A new query replaces the running match and
    /// starts from the first row. New items wait for the running match to
    /// end, or a stream of them would keep replacing it before it shows
    /// anything; they keep the cursor on its item, if it still matches.
    fn update_matches(&mut self, query_changed: bool, cx: &mut Context<Self>) {
        if query_changed {
            self.reset_cursor = true;
        } else if self.matching.is_some() {
            self.match_again = true;
            return;
        }
        self.match_again = false;
        let query = self.query.read(cx).text().to_string();
        let chunks = self.haystacks.clone();
        let match_on = self.delegate.match_on();
        let keep_order = match self.delegate.order_strategy() {
            OrderStrategy::BestMatch => false,
            OrderStrategy::PreserveWhenUnfiltered => query.trim().is_empty(),
            OrderStrategy::Preserve => true,
        };
        self.matching = Some(cx.spawn(async move |this, cx| {
            let results = cx.background_spawn(async move {
                let haystacks: Vec<&Utf32String> = chunks.iter().flat_map(|chunk| chunk.iter()).collect();
                find_matches(&query, &haystacks, MAX_SHOWN, match_on, keep_order)
            }).await;
            let _ = this.update(cx, |this, cx| {
                this.matching = None;
                let reset_cursor = std::mem::take(&mut this.reset_cursor);
                let selected_item = (!reset_cursor).then(|| this.results.matches.get(this.selected).map(|m| m.index)).flatten();
                this.results = results;
                let row = selected_item.and_then(|item| this.results.matches.iter().position(|m| m.index == item));
                this.selected = row.unwrap_or(0);
                match row {
                    Some(row) => this.scroll_handle.scroll_to_item(row, ScrollStrategy::Nearest),
                    None => this.scroll_handle.scroll_to_item(0, ScrollStrategy::Top),
                }
                if this.match_again {
                    this.update_matches(false, cx);
                }
                cx.notify();
            });
        }));
    }

    /// Moves the cursor by `rows` (up when negative), stopping at the ends.
    fn move_selection(&mut self, rows: isize, cx: &mut Context<Self>) {
        let Some(last) = self.results.matches.len().checked_sub(1) else { return };
        self.selected = self.selected.saturating_add_signed(rows).min(last);
        self.scroll_handle.scroll_to_item(self.selected, ScrollStrategy::Nearest);
        cx.notify();
    }

    fn confirm(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.confirm_row(self.selected, window, cx);
    }

    fn confirm_row(&mut self, row: usize, window: &mut Window, cx: &mut Context<Self>) {
        // Enter before the items or the matches arrive does nothing
        let Some(item) = self.results.matches.get(row).and_then(|m| self.items.get(m.index)) else {
            return;
        };
        self.delegate.confirm(item, window, cx);
        cx.emit(ModalDismissed);
    }

    /// Runs the delegate's action `index` on the item under the cursor.
    fn run_action(&mut self, index: usize, window: &mut Window, cx: &mut Context<Self>) {
        let Some(action) = self.delegate.actions().into_iter().nth(index) else { return };
        let row = self.selected;
        let Some(item) = self.results.matches.get(row).and_then(|m| self.items.get(m.index)) else {
            return;
        };
        match (action.run)(&mut self.delegate, item, window, cx) {
            AfterAction::Close => cx.emit(ModalDismissed),
            AfterAction::RemoveItem => self.remove_row(row, cx),
            AfterAction::Stay => {}
        }
    }

    /// Takes the item of `row` out of the list, keeping the cursor on the same row.
    fn remove_row(&mut self, row: usize, cx: &mut Context<Self>) {
        let Some(removed) = self.results.matches.get(row).map(|m| m.index) else { return };
        self.items.remove(removed);
        let texts: Vec<Utf32String> = self.haystacks
            .iter()
            .flat_map(|chunk| chunk.iter())
            .enumerate()
            .filter(|(index, _)| *index != removed)
            .map(|(_, text)| text.clone())
            .collect();
        self.haystacks = vec![Arc::new(texts)];
        self.results.matches.remove(row);
        for item_match in &mut self.results.matches {
            if item_match.index > removed {
                item_match.index -= 1;
            }
        }
        self.results.total = self.results.total.saturating_sub(1);
        self.selected = row.min(self.results.matches.len().saturating_sub(1));
        // A match still running counts the item: it starts again without it
        if self.matching.take().is_some() {
            self.update_matches(false, cx);
        }
        cx.notify();
    }

    /// The delegate's actions with their keys, under the list.
    fn render_actions(actions: &[PickerAction<D>], window: &Window, cx: &App) -> Option<Div> {
        if actions.is_empty() {
            return None;
        }
        let theme = cx.theme();
        let hints = actions.iter().map(|action| {
            // Unbound, the action can't run: it isn't shown
            let keys = keys_for_action(action.action.name(), window, cx)?;
            Some(div().flex().flex_row().items_center().gap_1().child(KeyHint::new(keys, true)).child(action.label))
        });
        let hints: Vec<Div> = hints.flatten().collect();
        if hints.is_empty() {
            return None;
        }
        Some(
            div()
                .flex()
                .flex_row()
                .justify_end()
                .gap_3()
                .px_2()
                .py_1()
                .border_t_1()
                .border_color(theme.border)
                .text_color(theme.text_muted)
                .children(hints)
        )
    }

    fn render_rows(&mut self, range: Range<usize>, window: &mut Window, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let theme = *cx.theme();
        range
            .filter_map(|row| {
                let item_match = self.results.matches.get(row)?;
                let item = self.items.get(item_match.index)?;
                let selected = row == self.selected;
                let content = self.delegate.render_item(item, item_match, selected, window, cx);
                Some(
                    div()
                        .id(row)
                        .h(px(ROW_HEIGHT))
                        .px_2()
                        .w_full()
                        .flex()
                        .items_center()
                        .cursor_pointer()
                        .when(selected, |el| el.bg(theme.selected_background))
                        .when(!selected, |el| el.hover(|el| el.bg(theme.hover_background)))
                        .on_click(cx.listener(move |this, _, window, cx| this.confirm_row(row, window, cx)))
                        .child(div().flex_1().min_w_0().child(content))
                        .into_any_element(),
                )
            })
            .collect()
    }

    fn render_status(&self, theme: &Theme) -> Option<AnyElement> {
        let message = |text: SharedString| div().px_2().py_1().text_color(theme.text_muted).child(text);
        if let Some(error) = &self.error {
            return Some(message(error.clone()).text_color(theme.error).into_any_element());
        }
        if !self.results.matches.is_empty() {
            return None;
        }
        let text = match (self.loading, self.items.is_empty()) {
            (true, true) => "Loading...",
            (true, false) => "No matches yet",
            (false, _) => "No matches",
        };
        Some(message(text.into()).into_any_element())
    }
}

impl<D: PickerDelegate> Focusable for Picker<D> {
    fn focus_handle(&self, cx: &App) -> FocusHandle {
        self.query.focus_handle(cx)
    }
}

impl<D: PickerDelegate> Render for Picker<D> {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = *cx.theme();
        let actions = self.delegate.actions();
        let action_hints = Self::render_actions(&actions, window, cx);
        // A uniform list takes no height from its content
        let list_height = ROW_HEIGHT * self.results.matches.len().min(MAX_LIST_ROWS) as f32;
        let count = (!self.items.is_empty()).then(|| format!("{}/{}", self.results.total, self.items.len()));

        div()
            .key_context(KEY_CONTEXT)
            .on_action(cx.listener(|this, _: &SelectNext, _, cx| this.move_selection(1, cx)))
            .on_action(cx.listener(|this, _: &SelectPrev, _, cx| this.move_selection(-1, cx)))
            .on_action(cx.listener(|this, _: &SelectNextPage, _, cx| this.move_selection(PAGE_ROWS as isize, cx)))
            .on_action(cx.listener(|this, _: &SelectPrevPage, _, cx| this.move_selection(-(PAGE_ROWS as isize), cx)))
            .on_action(cx.listener(|this, _: &Confirm, window, cx| this.confirm(window, cx)))
            .on_action(cx.listener(|_, _: &Dismiss, _, cx| cx.emit(ModalDismissed)))
            .map(|mut el| {
                let picker = cx.entity().downgrade();
                for (index, action) in actions.iter().enumerate() {
                    let picker = picker.clone();
                    el = el.on_boxed_action(action.action.as_ref(), move |_, window, cx| {
                        let _ = picker.update(cx, |picker, cx| picker.run_action(index, window, cx));
                    });
                }
                el
            })
            .w(px(WIDTH))
            .flex()
            .flex_col()
            .bg(theme.background)
            .border_1()
            .border_color(theme.border)
            .rounded_md()
            .shadow_lg()
            .overflow_hidden()
            .child(
                div()
                    .flex()
                    .flex_row()
                    .items_center()
                    .gap_2()
                    .p_2()
                    .border_b_1()
                    .border_color(theme.border)
                    .child(div().flex_none().font_weight(FontWeight::BOLD).child(self.delegate.title()))
                    // The delegate's keys come from its context: the query has the focus
                    .child(
                        div()
                            .flex_1()
                            .when_some(self.delegate.key_context(), |el, context| el.key_context(context))
                            .child(self.query.clone())
                    )
                    // The search already works on the items found so far
                    .when(self.loading, |el| el.child(spinner("picker-loading")))
                    .children(count.map(|count| div().flex_none().text_color(theme.text_muted).child(count)))
            )
            .children(self.render_status(&theme))
            .child(
                uniform_list("picker-items", self.results.matches.len(), cx.processor(Self::render_rows))
                    .track_scroll(&self.scroll_handle)
                    .h(px(list_height))
            )
            .children(self.note.clone().map(|note| {
                div()
                    .px_2()
                    .py_1()
                    .border_t_1()
                    .border_color(theme.border)
                    .text_color(theme.warning)
                    .child(note)
            }))
            .children(action_hints)
    }
}

/// The frame of the less important text of a row, like a path next to a name:
/// smaller and dimmed.
pub fn secondary_text(theme: &Theme) -> Div {
    div()
        .text_size(px(11.0))
        .text_color(theme.text_muted)
}

/// `text` with the byte `ranges` drawn as matched characters.
pub fn highlighted_text(text: impl Into<SharedString>, ranges: Vec<Range<usize>>, cx: &App) -> StyledText {
    let style = HighlightStyle {
        color: Some(cx.theme().match_border),
        font_weight: Some(FontWeight::BOLD),
        ..Default::default()
    };
    StyledText::new(text).with_highlights(ranges.into_iter().map(|range| (range, style)))
}
