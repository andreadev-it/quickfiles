use std::collections::BTreeSet;
use std::path::PathBuf;
use std::sync::Arc;

use gpui::{App, ElementId, SharedString, Entity, Hsla, IntoElement, Pixels, RenderOnce, UniformListScrollHandle, Window, point, px, uniform_list, prelude::*};

use quickfiles_core::files::{ItemType, QuickItem};
use crate::components::{EventHandler, TextInput};
use crate::components::item::{Item, item};
use crate::colors;
use crate::features::files::{format_date, format_size};
use crate::features::filter::Matcher;
use crate::structs::{Clipboard, ClipboardOperation};

#[derive(Clone, Debug)]
pub struct ItemClickedEvent {
    pub item: QuickItem,
    pub index: usize
}

/// A row whose name is being written.
#[derive(Clone)]
pub enum NameEditing {
    /// The item at this path is being renamed
    Rename(PathBuf, Entity<TextInput>),
    /// A new item is being named, in a row under the current one
    Create(Entity<TextInput>),
}

#[derive(IntoElement)]
pub struct ItemList {
    id: ElementId,
    items: Entity<Vec<QuickItem>>,
    current: Option<usize>,
    /// Paths of the items to show as selected
    selection: BTreeSet<PathBuf>,
    clipboard: Option<Clipboard>,
    relative_numbers: bool,
    show_size: bool,
    show_date: bool,
    editing: Option<NameEditing>,
    /// Outlines what it matches in the names
    highlight: Option<Matcher>,
    scroll_handle: Option<UniformListScrollHandle>,
    on_item_clicked: Option<EventHandler<ItemClickedEvent>>
}

impl ItemList {
    pub fn current(mut self, idx: Option<usize>) -> Self {
        self.current = idx;
        self
    }

    pub fn selection(mut self, paths: BTreeSet<PathBuf>) -> Self {
        self.selection = paths;
        self
    }

    pub fn clipboard(mut self, clipboard: Option<Clipboard>) -> Self {
        self.clipboard = clipboard;
        self
    }

    /// Shows before each row its distance from the current one, vim style;
    /// the current row shows its own number.
    pub fn relative_numbers(mut self, enabled: bool) -> Self {
        self.relative_numbers = enabled;
        self
    }

    /// Shows the size and the modification date after the names.
    pub fn columns(mut self, show_size: bool, show_date: bool) -> Self {
        self.show_size = show_size;
        self.show_date = show_date;
        self
    }

    pub fn editing(mut self, editing: Option<NameEditing>) -> Self {
        self.editing = editing;
        self
    }

    pub fn highlight(mut self, matcher: Option<Matcher>) -> Self {
        self.highlight = matcher;
        self
    }

    pub fn track_scroll(mut self, handle: &UniformListScrollHandle) -> Self {
        self.scroll_handle = Some(handle.clone());
        self
    }

    pub fn on_item_clicked(mut self, handler: impl Fn(ItemClickedEvent, &mut Window, &mut App) + 'static) -> Self {
        self.on_item_clicked = Some(Arc::new(handler));
        self
    }
}


impl RenderOnce for ItemList {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let items = self.items.read(cx).clone();
        let item_count = items.len();
        let items = Arc::new(items);
        let current = self.current;
        let on_click = self.on_item_clicked;
        let scroll_handle = self.scroll_handle;
        let selection = self.selection;
        let clipboard = self.clipboard;
        let (renaming, creating) = match self.editing {
            Some(NameEditing::Rename(path, input)) => (Some((path, input)), None),
            Some(NameEditing::Create(input)) => (None, Some(input)),
            None => (None, None),
        };
        let new_row = creating.as_ref().map(|_| new_row_index(current));
        let highlight = self.highlight;
        let (show_size, show_date) = (self.show_size, self.show_date);
        // Relative numbers need a current row to count from
        let number_origin = current.filter(|_| self.relative_numbers);
        let digits = item_count.to_string().len();

        uniform_list(
            self.id,
            item_count + new_row.is_some() as usize,
            move |range, _win, _cx| {
                range.map(|row| {
                    if let Some(input) = creating.as_ref().filter(|_| Some(row) == new_row) {
                        return new_item_row(row, input.clone(), show_size, show_date)
                            .when(number_origin.is_some(), |i| i.line_number_space(digits));
                    }
                    let idx = match new_row {
                        Some(new_row) if row > new_row => row - 1,
                        _ => row,
                    };
                    let entry = items[idx].clone();
                    let action = on_click.clone();
                    let item_clone = entry.clone();

                    // The selection shows over the clipboard, when an item is in both
                    let marked_bg = if selection.contains(&item_clone.path) {
                        Some(colors::BACKGROUND_SELECTED)
                    } else {
                        match clipboard.as_ref().and_then(|clipboard| clipboard.operation_on(&item_clone.path)) {
                            Some(ClipboardOperation::Cut) => Some(colors::BACKGROUND_CUT),
                            Some(ClipboardOperation::Copy) => Some(colors::BACKGROUND_COPIED),
                            None => None,
                        }
                    };
                    let is_current = Some(idx) == current;

                    let name_input = renaming.as_ref()
                        .filter(|(path, _)| *path == item_clone.path)
                        .map(|(_, input)| input.clone());

                    item(row, entry)
                        .name_input(name_input)
                        // Folders have no meaningful size: their column stays empty
                        .size(show_size.then(|| if item_clone.is_dir() { "".into() } else { format_size(item_clone.size).into() }))
                        .date(show_date.then(|| item_clone.modified.map(format_date).unwrap_or_default().into()))
                        .highlights(highlight.as_ref().map(|matcher| matcher.ranges(&item_clone.file_name())).unwrap_or_default())
                        .map(|i| match (marked_bg, is_current) {
                            (Some(bg), true) => i.bg(under_cursor(bg)).border_color(colors::BORDER_COLOR),
                            (Some(bg), false) => i.bg(bg).border_color(colors::BORDER_COLOR),
                            (None, true) => i.bg(colors::BACKGROUND_ACTIVE),
                            (None, false) => i.hover(|i| i.bg(colors::BACKGROUND_ACTIVE)),
                        })
                        .when_some(number_origin, |i, origin| {
                            let number = if idx == origin { idx + 1 } else { idx.abs_diff(origin) };
                            i.line_number(number, digits)
                        })
                        .on_mouse_down(
                            gpui::MouseButton::Left,
                            move |_, win, app| {
                                if let Some(handler) = &action {
                                    handler(
                                        ItemClickedEvent { item: item_clone.clone(), index: idx },
                                        win,
                                        app,
                                    );
                                }
                            },
                        )
                }).collect()
            },
        )
        .when_some(scroll_handle, |list, handle| list.track_scroll(&handle))
        .flex_basis(gpui::px(0.0))
        .flex_grow(1.0)
    }
}

/// Where the row of a new item goes: under the current one, or first.
pub fn new_row_index(current: Option<usize>) -> usize {
    current.map_or(0, |idx| idx + 1)
}

fn new_item_row(row: usize, input: Entity<TextInput>, show_size: bool, show_date: bool) -> Item {
    let entry = QuickItem {
        path: PathBuf::new(),
        item_type: ItemType::File,
        size: 0,
        modified: None,
        created: None,
        hidden: false,
    };
    item(row, entry)
        .name_input(Some(input))
        .size(show_size.then(SharedString::default))
        .date(show_date.then(SharedString::default))
}

/// A marked row's background, lighter under the cursor.
fn under_cursor(bg: Hsla) -> Hsla {
    Hsla { l: bg.l + 0.07, ..bg }
}

/// Sets the vertical scroll offset of a list tracked by `handle`.
pub fn set_scroll_offset(handle: &UniformListScrollHandle, y: Pixels) {
    handle.0.borrow().base_handle.set_offset(point(px(0.0), y));
}

/// Number of rows fully visible in a list tracked by `handle`.
/// Known only once the list has been laid out with some items.
pub fn visible_rows(handle: &UniformListScrollHandle, item_count: usize) -> Option<usize> {
    let row_height = row_height(handle, item_count)?;
    let viewport_height = handle.0.borrow().last_item_size?.item.height;
    Some((viewport_height / row_height).floor() as usize)
}

/// Scrolls a list tracked by `handle` by `rows` (down when positive),
/// without going past its top. GPUI keeps it from going past the bottom.
pub fn scroll_by_rows(handle: &UniformListScrollHandle, rows: isize, item_count: usize) {
    let Some(row_height) = row_height(handle, item_count) else { return };
    let offset = handle.0.borrow().base_handle.offset().y;
    // Scrolling down makes the offset more negative
    set_scroll_offset(handle, (offset - row_height * rows as f32).min(px(0.0)));
}

fn row_height(handle: &UniformListScrollHandle, item_count: usize) -> Option<Pixels> {
    let content_height = handle.0.borrow().last_item_size?.contents.height;
    (item_count > 0).then(|| content_height / item_count as f32)
}

pub fn item_list(id: impl Into<ElementId>, items: Entity<Vec<QuickItem>>) -> ItemList {
    ItemList {
        id: id.into(),
        items,
        current: None,
        selection: BTreeSet::new(),
        clipboard: None,
        relative_numbers: false,
        show_size: false,
        show_date: false,
        editing: None,
        highlight: None,
        scroll_handle: None,
        on_item_clicked: None,
    }
}
