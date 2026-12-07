use std::collections::BTreeSet;
use std::path::PathBuf;
use std::sync::Arc;

use gpui::{App, ElementId, Modifiers, MouseButton, ExternalDragPayload, ExternalPaths, FileDragPaths, SharedString, Entity, Hsla, IntoElement, Pixels, Point, RenderOnce, UniformListScrollHandle, Window, point, px, uniform_list, prelude::*};

use quickfiles_core::files::{ItemType, QuickItem};
use crate::components::{EventHandler, TextInput, drag_preview};
use crate::components::item::{Item, item};
use crate::structs::ThemeExtension;
use crate::features::files::{format_date, format_size};
use crate::features::filter::Matcher;
use crate::structs::{Clipboard, ClipboardOperation};

#[derive(Clone, Debug)]
pub struct ItemClickedEvent {
    pub item: QuickItem,
    pub index: usize,
    pub modifiers: Modifiers,
    /// 2 for a double click
    pub click_count: usize,
}

/// A row clicked with the right button, where the menu goes.
#[derive(Clone, Debug)]
pub struct ItemRightClickedEvent {
    pub item: QuickItem,
    pub index: usize,
    pub modifiers: Modifiers,
    pub position: Point<Pixels>,
}

/// Items dropped on the row of a folder, to be put inside it.
#[derive(Clone, Debug)]
pub struct FolderDropEvent {
    pub paths: Vec<PathBuf>,
    pub folder: PathBuf,
}

/// How close to the top or bottom of a list a drag scrolls it.
const DRAG_SCROLL_EDGE: Pixels = px(50.0);
/// How far a drag scrolls a list each time, at its very edge.
const DRAG_SCROLL_MAX_STEP: Pixels = px(20.0);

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
    on_item_clicked: Option<EventHandler<ItemClickedEvent>>,
    on_item_right_clicked: Option<EventHandler<ItemRightClickedEvent>>,
    on_drop_into_folder: Option<EventHandler<FolderDropEvent>>,
    on_drag_started: Option<EventHandler<usize>>,
    on_drag_hover: Option<EventHandler<Option<PathBuf>>>,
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

    pub fn on_item_right_clicked(mut self, handler: impl Fn(ItemRightClickedEvent, &mut Window, &mut App) + 'static) -> Self {
        self.on_item_right_clicked = Some(Arc::new(handler));
        self
    }

    /// Called with the index of the item a drag starts from.
    pub fn on_drag_started(mut self, handler: impl Fn(usize, &mut Window, &mut App) + 'static) -> Self {
        self.on_drag_started = Some(Arc::new(handler));
        self
    }

    /// Called while a drag moves over a row, with the path of the folder it
    /// shows, or `None` for a file.
    pub fn on_drag_hover(mut self, handler: impl Fn(Option<PathBuf>, &mut Window, &mut App) + 'static) -> Self {
        self.on_drag_hover = Some(Arc::new(handler));
        self
    }

    /// Lets the rows of folders receive dragged items. A folder can't
    /// receive itself.
    pub fn on_drop_into_folder(mut self, handler: impl Fn(FolderDropEvent, &mut Window, &mut App) + 'static) -> Self {
        self.on_drop_into_folder = Some(Arc::new(handler));
        self
    }
}


impl RenderOnce for ItemList {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = *cx.theme();
        let items = self.items.read(cx).clone();
        let item_count = items.len();
        let items = Arc::new(items);
        let current = self.current;
        let on_click = self.on_item_clicked;
        let on_right_click = self.on_item_right_clicked;
        let on_drop_into_folder = self.on_drop_into_folder;
        let on_drag_started = self.on_drag_started;
        let on_drag_hover = self.on_drag_hover;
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
        let dragged_selection = FileDragPaths::new(
            items.iter().filter(|item| selection.contains(&item.path)).map(|item| (item.path.clone(), item.is_dir()))
        );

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
                    let right_click = on_right_click.clone();
                    let right_clicked_item = entry.clone();
                    let folder_drop = on_drop_into_folder.clone().filter(|_| entry.is_dir());
                    let drag_started = on_drag_started.clone();
                    let hovered_folder = entry.is_dir().then(|| entry.path.clone());
                    let item_clone = entry.clone();

                    // The selection shows over the clipboard, when an item is in both
                    let marked_bg = if selection.contains(&item_clone.path) {
                        Some(theme.selected_background)
                    } else {
                        match clipboard.as_ref().and_then(|clipboard| clipboard.operation_on(&item_clone.path)) {
                            Some(ClipboardOperation::Cut) => Some(theme.cut_background),
                            Some(ClipboardOperation::Copy) => Some(theme.copied_background),
                            None => None,
                        }
                    };
                    let is_current = Some(idx) == current;
                    // Dragging a selected item drags the whole selection
                    let dragged = if selection.contains(&item_clone.path) {
                        dragged_selection.clone()
                    } else {
                        FileDragPaths::new([(item_clone.path.clone(), item_clone.is_dir())])
                    };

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
                            (Some(bg), true) => i.bg(under_cursor(bg)).border_color(theme.border),
                            (Some(bg), false) => i.bg(bg).border_color(theme.border),
                            (None, true) => i.bg(theme.hover_background),
                            (None, false) => i.hover(|i| i.bg(theme.hover_background)),
                        })
                        .when_some(number_origin, |i, origin| {
                            let number = if idx == origin { idx + 1 } else { idx.abs_diff(origin) };
                            i.line_number(number, digits)
                        })
                        .when_some(on_drag_hover.clone(), |i, handler| report_drag_hover(i, hovered_folder, handler))
                        .when_some(folder_drop, |i, handler| receive_into_folder(i, item_clone.path.clone(), handler))
                        .on_drag(dragged, move |paths, cursor_offset, window, cx| {
                            if let Some(handler) = &drag_started {
                                handler(idx, window, cx);
                            }
                            cx.new(|_| drag_preview(paths, cursor_offset))
                        })
                        .external_drag_payload(|paths: &FileDragPaths, _, _| Some(ExternalDragPayload::Files(paths.clone())))
                        .when_some(right_click, |i, handler| i.on_mouse_down(MouseButton::Right, move |evt, window, cx| {
                            handler(ItemRightClickedEvent {
                                item: right_clicked_item.clone(),
                                index: idx,
                                modifiers: evt.modifiers,
                                position: evt.position,
                            }, window, cx);
                        }))
                        // On release, so that pressing on a folder to drag it doesn't open it
                        .on_click(
                            move |evt, win, app| {
                                if let Some(handler) = &action {
                                    handler(
                                        ItemClickedEvent {
                                            item: item_clone.clone(),
                                            index: idx,
                                            modifiers: evt.modifiers(),
                                            click_count: evt.click_count(),
                                        },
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

fn report_drag_hover(row: Item, folder: Option<PathBuf>, handler: EventHandler<Option<PathBuf>>) -> Item {
    let external_folder = folder.clone();
    let external_handler = handler.clone();
    row.on_drag_move::<FileDragPaths>(move |evt, window, cx| {
        if evt.bounds.contains(&evt.event.position) {
            handler(folder.clone(), window, cx);
        }
    })
    .on_drag_move::<ExternalPaths>(move |evt, window, cx| {
        if evt.bounds.contains(&evt.event.position) {
            external_handler(external_folder.clone(), window, cx);
        }
    })
}

fn receive_into_folder(row: Item, folder: PathBuf, handler: EventHandler<FolderDropEvent>) -> Item {
    let (can_drop_folder, internal_folder, external_folder) = (folder.clone(), folder.clone(), folder);
    let external_handler = handler.clone();
    row.drag_over::<FileDragPaths>(|style, _, _, cx| style.border_color(cx.theme().cursor))
        .drag_over::<ExternalPaths>(|style, _, _, cx| style.border_color(cx.theme().cursor))
        .can_drop(move |value, _, _| match value.downcast_ref::<FileDragPaths>() {
            Some(paths) => paths.entries().iter().all(|(path, _)| *path != can_drop_folder),
            None => value.is::<ExternalPaths>(),
        })
        .on_drop(move |paths: &FileDragPaths, window, cx| handler(FolderDropEvent {
            paths: paths.entries().iter().map(|(path, _)| path.clone()).collect(),
            folder: internal_folder.clone(),
        }, window, cx))
        .on_drop(move |paths: &ExternalPaths, window, cx| external_handler(FolderDropEvent {
            paths: paths.paths().to_vec(),
            folder: external_folder.clone(),
        }, window, cx))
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

/// How much a drag at `position` scrolls a list tracked by `handle` each time:
/// faster closer to its top or bottom edge, upward when negative, zero away
/// from the edges and outside the list.
pub fn drag_scroll_step(handle: &UniformListScrollHandle, position: Point<Pixels>) -> Pixels {
    let bounds = handle.0.borrow().base_handle.bounds();
    if !bounds.contains(&position) {
        return px(0.0);
    }
    let from_top = position.y - bounds.top();
    let from_bottom = bounds.bottom() - position.y;
    if from_top < DRAG_SCROLL_EDGE {
        -DRAG_SCROLL_MAX_STEP * (1.0 - from_top / DRAG_SCROLL_EDGE)
    } else if from_bottom < DRAG_SCROLL_EDGE {
        DRAG_SCROLL_MAX_STEP * (1.0 - from_bottom / DRAG_SCROLL_EDGE)
    } else {
        px(0.0)
    }
}

/// Scrolls a list tracked by `handle` by `step` (down when positive), within its content.
pub fn scroll_by(handle: &UniformListScrollHandle, step: Pixels) {
    let base_handle = handle.0.borrow().base_handle.clone();
    // Scrolling down makes the offset more negative
    let offset = (base_handle.offset().y - step).clamp(-base_handle.max_offset().y, px(0.0));
    set_scroll_offset(handle, offset);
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
        on_item_right_clicked: None,
        on_drop_into_folder: None,
        on_drag_started: None,
        on_drag_hover: None,
    }
}
