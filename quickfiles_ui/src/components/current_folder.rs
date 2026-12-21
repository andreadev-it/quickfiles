use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::time::Duration;
use gpui::{Action, App, AsyncApp, ClipboardItem, SharedString, DragMoveEvent, Entity, EventEmitter, ExternalPaths, FileDragPaths, FocusHandle, Focusable, FontWeight, Render, ScrollStrategy, Subscription, Task, UniformListScrollHandle, WeakEntity, Window, actions, div, prelude::*, px};
use quickfiles_core::config::{DeleteMode, SortKey, SortOrder};
use quickfiles_core::paths::config_dir;
use quickfiles_core::protocol::FileOp;
use schemars::JsonSchema;
use serde::Deserialize;
use crate::structs::ThemeExtension;
use crate::daemon;
use crate::components::item_list::{ItemClickedEvent, ItemRightClickedEvent, NameEditing, drag_scroll_step, item_list, new_row_index, scroll_by, scroll_by_rows, set_scroll_offset, visible_rows};
use quickfiles_core::files::QuickItem;
use crate::structs::{ClipboardOperation, Folder, FolderContent, FolderEvent, FolderPanel, PathCacheEntry, ShownFolder, ShownFolderEvent, StateExtension, TabData, TabEvent, Toast, reload_folder};
use crate::features::execute::run_command;
use crate::features::markers::add_marker;
use crate::features::open_with::open_with;
use crate::features::transfer::{ItemsDropped, receive_drops, transfer_into};
use crate::features::files::sort_items;
use crate::features::filter::SearchQuery;
use crate::features::toasts::{ToastExtension, failures_toast, item_name};
use crate::input::counted_actions;
use crate::components::{EnterFolderRequested, ParentFolderRequested, ReplaceRequested, Search, spinner, SearchChanged, SearchConfirmed, SearchDismissed, KeyNotUsed, TextInput, show_confirm_dialog, show_context_menu};

actions!(current_folder, [Enter, OpenWith, GoToRoot, GoToTop, GoToBottom, ScrollHalfPageDown, ScrollHalfPageUp, ClearSelection, ToggleSortReverse, ToggleDirectoriesFirst, RefreshFolder, Delete, CutItems, CopyItems, Paste, ClearClipboard, OpenSearch, Create, YankPath, AddItemMarker, GoToConfig]);

#[derive(Clone, PartialEq, Deserialize, JsonSchema, Action)]
#[action(namespace = current_folder)]
pub struct Open {
    #[serde(default)]
    pub with: Option<String>,
}

/// Runs `command` in the current folder; `${folder}` and `${file}` become
/// the paths of the current folder and of the current item.
#[derive(Clone, PartialEq, Deserialize, JsonSchema, Action)]
#[action(namespace = current_folder)]
pub struct Execute {
    pub command: String,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize, JsonSchema)]
#[serde(rename_all = "lowercase")]
pub enum SelectionKind {
    #[default]
    All,
    Files,
    Folders,
}

#[derive(Clone, PartialEq, Deserialize, JsonSchema, Action)]
#[action(namespace = current_folder)]
pub struct SelectAll {
    #[serde(default)]
    pub kind: SelectionKind,
}

/// Edits the current item's name; `clear_name` empties it up to the extension.
#[derive(Clone, PartialEq, Deserialize, JsonSchema, Action)]
#[action(namespace = current_folder)]
pub struct Rename {
    #[serde(default)]
    pub clear_name: bool,
}

#[derive(Clone, PartialEq, Deserialize, JsonSchema, Action)]
#[action(namespace = current_folder)]
pub struct SortBy {
    pub key: SortKey,
}

counted_actions!(
    current_folder;
    SelectNext,
    SelectPrev,
    GoToParent,
    JumpBack,
    JumpForward,
    ToggleSelection,
);

pub const KEY_CONTEXT: &str = "CurrentFolder";
const DRAG_SCROLL_INTERVAL: Duration = Duration::from_millis(16);
const DRAG_HOVER_DELAY: Duration = Duration::from_millis(300);

/// Emitted when the selected item may have changed.
pub struct SelectedItemChanged(pub Option<QuickItem>);

pub struct CurrentFolder {
    // While the tab's next folder loads, the previous one may still be shown
    folder: ShownFolder,
    items: Entity<Vec<QuickItem>>,
    current: Option<usize>,
    tab: Entity<TabData>,
    tab_sub: Subscription,
    // The selection of the tab changes without events: redraw on its notifications
    tab_observer: Subscription,
    scroll_handle: UniformListScrollHandle,
    search: Option<Entity<Search>>,
    /// Only the items whose name it matches are shown
    filter: SearchQuery,
    editing: Option<NameEditing>,
    /// Scrolls the list while a drag stays near its top or bottom edge
    drag_scroll: Option<Task<()>>,
    /// The folder a drag rests on, which becomes the current item after a delay
    drag_hover: Option<(PathBuf, Task<()>)>,
    /// Exposed focus handle to allow the app root to focus the current folder
    pub focus_handle: FocusHandle
}

impl EventEmitter<SelectedItemChanged> for CurrentFolder {}
impl EventEmitter<ItemsDropped> for CurrentFolder {}

impl CurrentFolder {
    pub fn new(tab: Entity<TabData>, cx: &mut Context<Self>) -> Self {
        let relative_numbers = cx.state().relative_numbers.clone();
        cx.observe(&relative_numbers, |_, _, cx| cx.notify()).detach();
        let show_size = cx.state().show_size.clone();
        cx.observe(&show_size, |_, _, cx| cx.notify()).detach();
        let show_date = cx.state().show_date.clone();
        cx.observe(&show_date, |_, _, cx| cx.notify()).detach();
        let show_hidden = cx.state().show_hidden.clone();
        cx.observe(&show_hidden, |this, _, cx| this.rebuild_items(cx)).detach();
        let clipboard = cx.state().clipboard.clone();
        cx.observe(&clipboard, |_, _, cx| cx.notify()).detach();

        let path = tab.read(cx).path();
        let mut view = Self {
            folder: ShownFolder::default(),
            items: cx.new(|_| vec![]),
            current: None,
            tab_sub: cx.subscribe(&tab, Self::on_tab_event),
            tab_observer: cx.observe(&tab, |_, _, cx| cx.notify()),
            tab,
            scroll_handle: UniformListScrollHandle::new(),
            search: None,
            filter: SearchQuery::default(),
            editing: None,
            drag_scroll: None,
            drag_hover: None,
            focus_handle: cx.focus_handle()
        };
        view.on_path_changed(path, cx);
        view
    }

    pub fn set_tab(&mut self, tab: Entity<TabData>, cx: &mut Context<Self>) {
        // remember where we were in the tab we are leaving
        self.update_path_cache(cx);
        self.tab = tab;
        self.tab_sub = cx.subscribe(&self.tab, Self::on_tab_event);
        self.tab_observer = cx.observe(&self.tab, |_, _, cx| cx.notify());
        self.on_path_changed(self.tab.read(cx).path(), cx);
    }

    fn on_tab_event(&mut self, tab: Entity<TabData>, evt: &TabEvent, cx: &mut Context<Self>) {
        match evt {
            TabEvent::PathChanged => {
                let keep_selection = cx.state().config.read(cx).selection.keep_across_folders;
                if !keep_selection {
                    tab.update(cx, |tab, cx| tab.clear_selection(cx));
                }
                self.update_path_cache(cx);
                let path = tab.read(cx).path();
                self.on_path_changed(path, cx);
            },
            TabEvent::SelectionChanged => self.on_selection_changed(cx),
            TabEvent::SortChanged => self.rebuild_items(cx)
        }
    }

    pub fn on_path_changed(&mut self, path: PathBuf, cx: &mut Context<Self>) {
        self.close_search(cx);
        self.editing = None;
        ShownFolder::show(self, Some(path), true, cx);
        // Already shown, like by another tab: no event will tell, but the current
        // item, the order and the scroll are those of this tab
        if self.shows_tab_folder(cx) {
            self.restore_scroll(cx);
            self.rebuild_items(cx);
        }
    }

    /// Whether the shown folder is the tab's one: while the previous folder is
    /// still shown, its selection must not be written to the tab.
    fn shows_tab_folder(&self, cx: &App) -> bool {
        self.folder.folder().is_some_and(|folder| folder.read(cx).path() == self.tab.read(cx).path())
    }

    fn restore_scroll(&self, cx: &App) {
        let Some(folder) = self.folder.folder() else { return };
        // sync_selection then scrolls only if the selected item is not visible
        let offset = self.tab.read(cx).path_cache_entry(folder.read(cx).path())
            .map(|entry| entry.scroll_offset)
            .unwrap_or_default();
        set_scroll_offset(&self.scroll_handle, offset);
    }

    fn rebuild_items(&mut self, cx: &mut Context<Self>) {
        let mut items = self.folder.folder()
            .map(|folder| folder.read(cx).items().to_vec())
            .unwrap_or_default();
        if !*cx.state().show_hidden.read(cx) {
            items.retain(|item| !item.hidden);
        }
        sort_items(&mut items, &self.tab.read(cx).sort());
        let matcher = self.filter.matcher();
        items.retain(|item| matcher.matches(&item.file_name()));
        self.items.update(cx, |current, _| *current = items);
        self.sync_selection(cx);
        cx.notify();
    }

    /// Saves selection and scroll of the loaded folder in the tab's path cache.
    fn update_path_cache(&self, cx: &mut Context<Self>) {
        let Some(folder) = self.folder.folder().map(|folder| folder.read(cx)) else { return };
        // Nothing shown yet: the entry remembered from the last visit stays
        if let FolderContent::Loading = folder.content() {
            return;
        }
        let path = folder.path().to_path_buf();
        let entry = PathCacheEntry {
            selected: self.current
                .and_then(|idx| self.items.read(cx).get(idx))
                .map(|item| item.file_name().into_owned()),
            scroll_offset: self.scroll_handle.0.borrow().base_handle.offset().y,
        };
        self.tab.update(cx, |tab, _| tab.update_path_cache(path, entry));
    }

    fn on_selection_changed(&mut self, cx: &mut Context<Self>) {
        let selected = self.tab.read(cx).selected();
        let items = self.items.read(cx);
        // Selections made here are already cached: only resync on external ones
        let in_sync = self.current
            .and_then(|idx| items.get(idx))
            .map(|item| item.file_name().into_owned()) == selected;
        if !in_sync {
            self.sync_selection(cx);
            cx.notify();
        }
    }

    /// Looks up the tab's selected item in the loaded items. If it is missing,
    /// falls back to the first item and writes it back to the tab.
    fn sync_selection(&mut self, cx: &mut Context<Self>) {
        if !self.shows_tab_folder(cx) {
            return;
        }
        // Without items the fallback would replace the selection the tab remembers
        if self.folder.folder().is_some_and(|folder| matches!(folder.read(cx).content(), FolderContent::Loading)) {
            self.current = None;
            self.emit_selected_item(cx);
            return;
        }
        let tab = self.tab.clone();
        let selected = tab.read(cx).selected();
        let items = self.items.read(cx);
        let found = selected
            .as_ref()
            .and_then(|name| items.iter().position(|item| item.file_name() == name.as_str()));
        let idx = found.or(if items.is_empty() { None } else { Some(0) });
        let fallback_name = match found {
            Some(_) => None,
            None => Some(idx.map(|i| items[i].file_name().into_owned()))
        };

        self.current = idx;
        if let Some(i) = idx {
            self.scroll_handle.scroll_to_item(i, ScrollStrategy::Nearest);
        }
        if let Some(name) = fallback_name {
            tab.update(cx, |tab, cx| tab.select(name, cx));
        }
        self.emit_selected_item(cx);
    }

    fn select_index(&mut self, idx: usize, cx: &mut Context<Self>) {
        if self.make_current(idx, cx) {
            self.scroll_handle.scroll_to_item(idx, ScrollStrategy::Nearest);
        }
    }

    /// Makes the item at `idx` the current one without scrolling to it;
    /// false when it can't be.
    fn make_current(&mut self, idx: usize, cx: &mut Context<Self>) -> bool {
        if !self.shows_tab_folder(cx) {
            return false;
        }
        let Some(name) = self.items.read(cx).get(idx).map(|item| item.file_name().into_owned()) else {
            return false;
        };
        self.current = Some(idx);
        self.tab.update(cx, |tab, cx| tab.select(Some(name), cx));
        self.emit_selected_item(cx);
        cx.notify();
        true
    }

    fn emit_selected_item(&mut self, cx: &mut Context<Self>) {
        let item = self.selected_item(cx);
        cx.emit(SelectedItemChanged(item));
    }

    // Moves stop at the first and last item
    fn select_next(&mut self, action: &SelectNext, _: &mut Window, cx: &mut Context<Self>) {
        let last = self.items.read(cx).len().saturating_sub(1);
        if let Some(idx) = self.current && idx < last {
            self.select_index(idx.saturating_add(action.count).min(last), cx);
        }
    }

    fn select_prev(&mut self, action: &SelectPrev, _: &mut Window, cx: &mut Context<Self>) {
        if let Some(idx) = self.current && idx > 0 {
            self.select_index(idx.saturating_sub(action.count), cx);
        }
    }
    
    fn go_top(&mut self, _: &GoToTop, _: &mut Window, cx: &mut Context<Self>) {
        self.select_index(0, cx);
    }

    fn go_bottom(&mut self, _: &GoToBottom, _: &mut Window, cx: &mut Context<Self>) {
        let last = self.items.read(cx).len();
        if last > 0 {
            self.select_index(last-1, cx);
        }
    }

    fn scroll_half_page_down(&mut self, _: &ScrollHalfPageDown, _: &mut Window, cx: &mut Context<Self>) {
        self.scroll_half_page(true, cx);
    }

    fn scroll_half_page_up(&mut self, _: &ScrollHalfPageUp, _: &mut Window, cx: &mut Context<Self>) {
        self.scroll_half_page(false, cx);
    }

    /// Scrolls the view and moves the selection by half the visible rows, so the
    /// selection keeps its place on screen until the list can't scroll anymore.
    fn scroll_half_page(&mut self, down: bool, cx: &mut Context<Self>) {
        let len = self.items.read(cx).len();
        let (Some(idx), Some(visible)) = (self.current, visible_rows(&self.scroll_handle, len)) else {
            return;
        };
        let rows = (visible / 2).max(1);
        let (target, scroll) = if down {
            ((idx + rows).min(len - 1), rows as isize)
        } else {
            (idx.saturating_sub(rows), -(rows as isize))
        };
        scroll_by_rows(&self.scroll_handle, scroll, len);
        self.select_index(target, cx);
    }

    fn go_parent(&mut self, action: &GoToParent, _: &mut Window, cx: &mut Context<Self>) {
        self.tab.update(cx, |tab, cx| {
            // A single navigation, stopping at the root: navigate_to selects
            // the folder we came from
            let ancestor = tab.path().ancestors().skip(1).take(action.count).last().map(|p| p.to_path_buf());
            if let Some(ancestor) = ancestor {
                tab.navigate_to(ancestor, cx);
            }
        });
    }

    /// Goes to the root of the current device, like `/` or `D:\`.
    fn go_root(&mut self, _: &GoToRoot, _: &mut Window, cx: &mut Context<Self>) {
        self.tab.update(cx, |tab, cx| {
            let path = tab.path();
            if let Some(root) = path.ancestors().last().filter(|root| *root != path) {
                tab.navigate_to(root.to_path_buf(), cx);
            }
        });
    }

    fn go_config(&mut self, _: &GoToConfig, _: &mut Window, cx: &mut Context<Self>) {
        self.tab.update(cx, |tab, cx| {
            let path = config_dir();
            match path {
                None => cx.toast(Toast::error("Cannot retrieve configuration path").details("Something seems wrong in the setup. Please, check the logs or create an issue on Github.")),
                Some(path) => tab.navigate_to(path, cx),
            }
        });
    }

    fn jump_back(&mut self, action: &JumpBack, _: &mut Window, cx: &mut Context<Self>) {
        self.tab.update(cx, |tab, cx| tab.jump_back(action.count, cx));
    }

    fn jump_forward(&mut self, action: &JumpForward, _: &mut Window, cx: &mut Context<Self>) {
        self.tab.update(cx, |tab, cx| tab.jump_forward(action.count, cx));
    }

    fn toggle_selection(&mut self, action: &ToggleSelection, _: &mut Window, cx: &mut Context<Self>) {
        let Some(idx) = self.current else { return };
        let items = self.items.read(cx);
        let paths: Vec<PathBuf> = items.iter().skip(idx).take(action.count).map(|item| item.path.clone()).collect();
        let last = items.len().saturating_sub(1);
        self.tab.update(cx, |tab, cx| {
            for path in paths {
                tab.toggle_in_selection(path, cx);
            }
        });
        self.select_index(idx.saturating_add(action.count).min(last), cx);
    }

    /// A click selects the item alone; with ctrl (cmd on macOS) it adds the
    /// item to the selection or removes it, with shift it adds the items from
    /// the current one to it. A double click enters the folder or opens the file.
    fn click_item(&mut self, evt: ItemClickedEvent, window: &mut Window, cx: &mut Context<Self>) {
        if evt.click_count >= 2 {
            // Selected by the first click, while the user only wanted to enter it
            if evt.item.is_dir() {
                self.tab.update(cx, |tab, cx| tab.remove_from_selection(&evt.item.path, cx));
            }
            self.select_index(evt.index, cx);
            self.enter(&Enter, window, cx);
            return;
        }
        if evt.modifiers.shift {
            let start = self.current.unwrap_or(evt.index);
            let (first, last) = (start.min(evt.index), start.max(evt.index));
            let paths: Vec<PathBuf> = self.items.read(cx)
                .iter()
                .skip(first)
                .take(last - first + 1)
                .map(|item| item.path.clone())
                .collect();
            self.tab.update(cx, |tab, cx| tab.add_to_selection(paths, cx));
        } else if evt.modifiers.secondary(cx) {
            self.tab.update(cx, |tab, cx| tab.toggle_in_selection(evt.item.path.clone(), cx));
        } else {
            self.tab.update(cx, |tab, cx| {
                tab.clear_selection(cx);
                tab.add_to_selection([evt.item.path.clone()], cx);
            });
        }
        self.select_index(evt.index, cx);
    }

    fn select_all(&mut self, action: &SelectAll, _: &mut Window, cx: &mut Context<Self>) {
        let paths = self.items.read(cx)
            .iter()
            .filter(|item| match action.kind {
                SelectionKind::All => true,
                SelectionKind::Files => !item.is_dir(),
                SelectionKind::Folders => item.is_dir(),
            })
            .map(|item| item.path.clone())
            .collect();
        self.tab.update(cx, |tab, cx| tab.replace_selection(paths, cx));
        cx.notify();
    }

    /// Clears the selection or, when there is none, closes the search.
    fn clear_selection(&mut self, _: &ClearSelection, _: &mut Window, cx: &mut Context<Self>) {
        if self.tab.read(cx).selection().is_empty() {
            self.close_search(cx);
        } else {
            self.tab.update(cx, |tab, cx| tab.clear_selection(cx));
        }
        cx.notify();
    }

    fn sort_by(&mut self, action: &SortBy, _: &mut Window, cx: &mut Context<Self>) {
        self.tab.update(cx, |tab, cx| tab.sort_by(action.key, cx));
    }

    fn toggle_sort_reverse(&mut self, _: &ToggleSortReverse, _: &mut Window, cx: &mut Context<Self>) {
        self.tab.update(cx, |tab, cx| tab.toggle_sort_reverse(cx));
    }

    fn toggle_directories_first(&mut self, _: &ToggleDirectoriesFirst, _: &mut Window, cx: &mut Context<Self>) {
        self.tab.update(cx, |tab, cx| tab.toggle_directories_first(cx));
    }

    /// Reads the current folder again from disk, keeping selection and scroll.
    fn refresh_folder(&mut self, _: &RefreshFolder, _: &mut Window, cx: &mut Context<Self>) {
        self.update_path_cache(cx);
        if let Some(folder) = self.folder.folder() {
            reload_folder(folder, cx).detach();
        }
    }

    /// Marks the current item, when it is a folder, without a letter.
    fn add_item_marker(&mut self, _: &AddItemMarker, _: &mut Window, cx: &mut Context<Self>) {
        if let Some(item) = self.selected_item(cx).filter(|item| item.is_dir()) {
            add_marker(None, item.path, cx);
        }
    }

    fn right_click_item(&mut self, evt: ItemRightClickedEvent, window: &mut Window, cx: &mut Context<Self>) {
        self.select_index(evt.index, cx);
        let mut entries: Vec<(SharedString, Box<dyn Action>)> = Vec::new();
        if evt.item.is_dir() {
            entries.push(("Add marker".into(), Box::new(AddItemMarker)));
        } else {
            entries.push(("Open with...".into(), Box::new(OpenWith)));
        }
        show_context_menu(entries, &self.focus_handle, evt.position, window, cx);
    }

    /// Copies the current item path into the clipboard
    fn yank_path(&mut self, _: &YankPath, _: &mut Window, cx: &mut Context<Self>) {
        if let Some(item) = self.selected_item(cx) {
            let path = item.path.to_string_lossy().to_string();
            cx.write_to_clipboard(ClipboardItem::new_string(path.clone()));
            cx.toast(Toast::info("Path copied to clipboard").details(path));
        }
    }

    /// Deletes the selected items, or the current one when none is selected,
    /// as `delete_mode` in the configuration says.
    fn delete(&mut self, _: &Delete, _: &mut Window, cx: &mut Context<Self>) {
        let paths = self.target_paths(cx);
        // TODO: ask for confirmation when the mode is Permanent, once dialogs exist
        let mode = cx.state().config.read(cx).delete_mode;
        let folder = self.folder.folder().map(|folder| folder.downgrade());
        let folder_path = self.tab.read(cx).path();
        let shown: Vec<PathBuf> = self.items.read(cx).iter().map(|item| item.path.clone()).collect();
        let current = self.current;
        let tab = self.tab.downgrade();
        cx.spawn(async move |_, cx| {
            let total = paths.len();
            let ops = paths.iter()
                .map(|path| match mode {
                    DeleteMode::Trash => FileOp::Trash { path: path.clone() },
                    DeleteMode::Permanent => FileOp::Delete { path: path.clone() },
                })
                .collect();
            let mut results = cx.update(|cx| daemon::file_ops(ops, cx));
            let mut deleted = HashSet::new();
            let mut failures = Vec::new();
            for path in paths {
                let Some(result) = results.next().await else { break };
                match result {
                    Ok(()) => {
                        let _ = tab.update(cx, |tab, cx| tab.remove_from_selection(&path, cx));
                        deleted.insert(path);
                    }
                    Err(e) => {
                        log::error!("Could not delete {}: {e}", path.display());
                        failures.push((item_name(&path), e.to_string()));
                    }
                }
            }
            if let Some(toast) = failures_toast(&failures, total, |items| format!("Could not delete {items}")) {
                cx.toast(toast);
            }

            // update selected item if needed
            if current.is_some_and(|idx| shown.get(idx).is_some_and(|path| deleted.contains(path))) {
                let remaining: Vec<&PathBuf> = shown.iter().filter(|path| !deleted.contains(*path)).collect();
                let next = current.and_then(|current| remaining.get(current).or(remaining.last()));
                let next_name = next.and_then(|path| path.file_name()).map(|name| name.to_string_lossy().into_owned());
                let _ = tab.update(cx, |tab, cx| {
                    // The tab may have moved elsewhere while deleting
                    if tab.path() == folder_path {
                        tab.select(next_name, cx);
                    }
                });
            }

            reload(folder, cx).await;
        }).detach();
    }

    fn cut_items(&mut self, _: &CutItems, _: &mut Window, cx: &mut Context<Self>) {
        self.put_in_clipboard(ClipboardOperation::Cut, cx);
    }

    fn copy_items(&mut self, _: &CopyItems, _: &mut Window, cx: &mut Context<Self>) {
        self.put_in_clipboard(ClipboardOperation::Copy, cx);
    }

    fn put_in_clipboard(&mut self, operation: ClipboardOperation, cx: &mut Context<Self>) {
        let paths = self.target_paths(cx).into_iter().collect();
        cx.update_state(|state, cx| state.set_clipboard(operation, paths, cx));
        self.tab.update(cx, |tab, cx| tab.clear_selection(cx));
    }

    fn clear_clipboard(&mut self, _: &ClearClipboard, _: &mut Window, cx: &mut Context<Self>) {
        cx.update_state(|state, cx| state.clear_clipboard(cx));
    }

    /// Moves or copies the clipboard's items into the tab's folder. The ones
    /// already there are skipped; once moved, cut items leave the clipboard.
    fn paste(&mut self, _: &Paste, _: &mut Window, cx: &mut Context<Self>) {
        let Some(clipboard) = cx.state().clipboard.read(cx).clone() else { return };
        let destination = self.tab.read(cx).path();
        let operation = clipboard.operation;

        let (already_there, to_paste): (Vec<PathBuf>, Vec<PathBuf>) = clipboard.paths.into_iter()
            .partition(|path| path.parent() == Some(destination.as_path()));
        if operation == ClipboardOperation::Cut {
            cx.update_state(|state, cx| {
                for path in &already_there {
                    state.remove_from_clipboard(path, cx);
                }
            });
        }
        let folder = self.folder.folder().map(|folder| folder.downgrade());
        cx.spawn(async move |_, cx| {
            transfer_into(destination, to_paste, operation, cx).await;
            reload(folder, cx).await;
        }).detach();
    }

    /// Makes the folder under a drag the current item once the drag rests on
    /// it for a moment. While the list scrolls, the rows move under the
    /// cursor, so none is opened.
    fn on_drag_hover(&mut self, folder: Option<PathBuf>, window: &mut Window, cx: &mut Context<Self>) {
        // Rows cut by the list's edges reach outside it
        let in_list = self.scroll_handle.0.borrow().base_handle.bounds().contains(&window.mouse_position());
        let folder = folder.filter(|folder| in_list && self.selected_item(cx).is_none_or(|item| item.path != *folder));
        let Some(folder) = folder else {
            self.drag_hover = None;
            return;
        };
        if self.drag_hover.as_ref().is_some_and(|(pending, _)| *pending == folder) {
            return;
        }
        let task = cx.spawn(async move |this, cx| {
            cx.background_executor().timer(DRAG_HOVER_DELAY).await;
            let _ = this.update(cx, |this, cx| {
                let Some((folder, _)) = this.drag_hover.take() else { return };
                if !cx.has_active_drag() || this.drag_scroll.is_some() {
                    return;
                }
                if let Some(idx) = this.items.read(cx).iter().position(|item| item.path == folder) {
                    this.make_current(idx, cx);
                }
            });
        });
        self.drag_hover = Some((folder, task));
    }

    fn on_drag_move<T>(&mut self, _: &DragMoveEvent<T>, window: &mut Window, cx: &mut Context<Self>) {
        if !self.scroll_handle.0.borrow().base_handle.bounds().contains(&window.mouse_position()) {
            self.drag_hover = None;
        }
        if self.drag_scroll.is_some() || drag_scroll_step(&self.scroll_handle, window.mouse_position()) == px(0.0) {
            return;
        }
        self.drag_scroll = Some(cx.spawn_in(window, async move |this, cx| loop {
            cx.background_executor().timer(DRAG_SCROLL_INTERVAL).await;
            let scrolling = this.update_in(cx, |this, window, cx| {
                let step = drag_scroll_step(&this.scroll_handle, window.mouse_position());
                if !cx.has_active_drag() || step == px(0.0) {
                    this.drag_scroll = None;
                    return false;
                }
                scroll_by(&this.scroll_handle, step);
                cx.notify();
                true
            });
            if !matches!(scrolling, Ok(true)) {
                return;
            }
        }));
    }

    /// The selected items or, when none is selected, the current one.
    fn target_paths(&self, cx: &App) -> Vec<PathBuf> {
        let selection = self.tab.read(cx).selection();
        if selection.is_empty() {
            self.selected_item(cx).map(|item| item.path).into_iter().collect()
        } else {
            selection.iter().cloned().collect()
        }
    }

    /// Navigates into the selected folder, or opens the selected file
    /// with the system's default application.
    fn enter(&mut self, _: &Enter, _: &mut Window, cx: &mut Context<Self>) {
        let Some(item) = self.selected_item(cx) else { return };
        if item.is_dir() {
            self.tab.update(cx, |tab, cx| tab.navigate_to(item.path, cx));
        } else {
            open_path(&item.path, None, cx);
        }
    }

    fn open(&mut self, action: &Open, _: &mut Window, cx: &mut Context<Self>) {
        if let Some(item) = self.selected_item(cx) {
            open_path(&item.path, action.with.clone(), cx);
        }
    }

    /// Asks which application to open the current item with, when it is a file.
    fn open_with(&mut self, _: &OpenWith, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(item) = self.selected_item(cx).filter(|item| !item.is_dir()) {
            open_with(item.path, window, cx);
        }
    }

    fn execute(&mut self, action: &Execute, _: &mut Window, cx: &mut Context<Self>) {
        let folder = self.tab.read(cx).path();
        let file = self.selected_item(cx).map(|item| item.path);
        if let Err(e) = run_command(&action.command, &folder, file.as_deref()) {
            log::error!("Could not run \"{}\": {}", action.command, e);
            cx.toast(Toast::error(format!("Could not run \"{}\"", action.command)).details(e.to_string()));
        }
    }

    /// The number of items of the shown folder, once it is loaded.
    pub fn item_count(&self, cx: &App) -> Option<usize> {
        match self.folder.folder()?.read(cx).content() {
            FolderContent::Loaded(items) => Some(items.len()),
            FolderContent::Loading | FolderContent::Failed(_) => None,
        }
    }

    pub fn selection_count(&self, cx: &App) -> usize {
        self.tab.read(cx).selection().len()
    }

    pub fn sort_order(&self, cx: &App) -> SortOrder {
        self.tab.read(cx).sort()
    }

    pub fn selected_item(&self, cx: &App) -> Option<QuickItem> {
        self.current.and_then(|idx| self.items.read(cx).get(idx).cloned())
    }
}

impl FolderPanel for CurrentFolder {
    fn shown_folder(&mut self) -> &mut ShownFolder {
        &mut self.folder
    }

    fn on_shown_folder_event(&mut self, event: ShownFolderEvent, cx: &mut Context<Self>) {
        let content_arrived = match event {
            ShownFolderEvent::Replaced => self.folder.folder()
                .is_some_and(|folder| !matches!(folder.read(cx).content(), FolderContent::Loading)),
            ShownFolderEvent::Folder(FolderEvent::Loaded) => true,
            ShownFolderEvent::Folder(FolderEvent::Changed) => false,
        };
        if content_arrived {
            self.restore_scroll(cx);
        }
        self.rebuild_items(cx);
    }
}

impl CurrentFolder {
    fn open_search(&mut self, _: &OpenSearch, window: &mut Window, cx: &mut Context<Self>) {
        let search = self.search.get_or_insert_with(|| {
            let search = cx.new(|cx| Search::new(window, cx));
            cx.subscribe_in(&search, window, Self::on_search_dismissed).detach();
            cx.subscribe(&search, Self::on_search_changed).detach();
            cx.subscribe_in(&search, window, Self::on_search_confirmed).detach();
            cx.subscribe_in(&search, window, Self::on_replace_requested).detach();
            cx.subscribe_in(&search, window, Self::on_enter_folder_requested).detach();
            cx.subscribe_in(&search, window, Self::on_parent_folder_requested).detach();
            search
        });
        window.focus(&search.focus_handle(cx), cx);
        cx.notify();
    }

    fn on_search_changed(&mut self, _: Entity<Search>, SearchChanged(query): &SearchChanged, cx: &mut Context<Self>) {
        self.filter = query.clone();
        self.rebuild_items(cx);
    }

    fn on_search_confirmed(&mut self, _: &Entity<Search>, _: &SearchConfirmed, window: &mut Window, cx: &mut Context<Self>) {
        window.focus(&self.focus_handle, cx);
    }

    fn on_enter_folder_requested(&mut self, _: &Entity<Search>, _: &EnterFolderRequested, window: &mut Window, cx: &mut Context<Self>) {
        let Some(item) = self.selected_item(cx).filter(|item| item.is_dir()) else { return };
        self.navigate_keeping_search(item.path, window, cx);
    }

    fn on_parent_folder_requested(&mut self, _: &Entity<Search>, _: &ParentFolderRequested, window: &mut Window, cx: &mut Context<Self>) {
        let Some(parent) = self.tab.read(cx).path().parent().map(Path::to_path_buf) else { return };
        self.navigate_keeping_search(parent, window, cx);
    }

    /// Navigates to `path`, then opens an empty search there.
    fn navigate_keeping_search(&mut self, path: PathBuf, window: &mut Window, cx: &mut Context<Self>) {
        self.tab.update(cx, |tab, cx| tab.navigate_to(path, cx));
        // Changing folder closes the search: deferred, this runs after it and opens an empty one
        cx.defer_in(window, |this, window, cx| this.open_search(&OpenSearch, window, cx));
    }

    fn on_search_dismissed(&mut self, _: &Entity<Search>, _: &SearchDismissed, window: &mut Window, cx: &mut Context<Self>) {
        self.close_search(cx);
        window.focus(&self.focus_handle, cx);
    }

    fn rename(&mut self, action: &Rename, window: &mut Window, cx: &mut Context<Self>) {
        self.start_rename(action.clear_name, window, cx);
    }

    fn start_rename(&mut self, clear_name: bool, window: &mut Window, cx: &mut Context<Self>) {
        let Some(item) = self.selected_item(cx) else { return };
        let name = item.file_name().into_owned();
        // A leading dot starts a hidden name, not an extension
        let stem_len = match name.rfind('.') {
            Some(dot) if dot > 0 && !item.is_dir() => dot,
            _ => name.len(),
        };
        let input = cx.new(|cx| {
            // Slicing at a '.' or at the end is on a char boundary
            let (text, selected) = if clear_name { (&name[stem_len..], 0..0) } else { (name.as_str(), 0..stem_len) };
            let mut input = TextInput::new(text, cx);
            input.select(selected, cx);
            input
        });
        cx.subscribe_in(&input, window, Self::on_rename_key).detach();
        window.focus(&input.focus_handle(cx), cx);
        self.editing = Some(NameEditing::Rename(item.path, input));
        cx.notify();
    }

    fn on_rename_key(&mut self, _: &Entity<TextInput>, KeyNotUsed(keystroke): &KeyNotUsed, window: &mut Window, cx: &mut Context<Self>) {
        match keystroke.unparse(cx.platform_info().os).as_str() {
            "enter" | "shift-enter" => self.finish_rename(window, cx),
            "escape" => self.cancel_editing(window, cx),
            "tab" => self.rename_next(window, cx),
            "shift-tab" => self.rename_prev(window, cx),
            _ => {}
        }
    }

    /// Renames the current item, then starts renaming the next one.
    fn rename_next(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(next) = self.current.map(|idx| idx + 1) else { return };
        if next < self.items.read(cx).len() {
            self.finish_rename(window, cx);
            self.select_index(next, cx);
            self.start_rename(false, window, cx);
        }
    }

    fn rename_prev(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(cur) = self.current else { return };
        if cur > 0 {
            self.finish_rename(window, cx);
            self.select_index(cur - 1, cx);
            self.start_rename(false, window, cx);
        }
    }

    /// Renames the item to the input's name, keeping it the current one.
    /// An empty name, or one with a path separator, is ignored.
    fn finish_rename(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(NameEditing::Rename(from, input)) = self.editing.take() else { return };
        window.focus(&self.focus_handle, cx);
        cx.notify();

        let new_name = input.read(cx).text().to_string();
        self.send_renames(vec![(from, new_name)], true, cx);
    }

    fn cancel_editing(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.editing = None;
        window.focus(&self.focus_handle, cx);
        cx.notify();
    }

    fn create(&mut self, _: &Create, window: &mut Window, cx: &mut Context<Self>) {
        if !self.shows_tab_folder(cx) {
            return;
        }
        let input = cx.new(|cx| TextInput::new("", cx));
        cx.subscribe_in(&input, window, Self::on_create_key).detach();
        window.focus(&input.focus_handle(cx), cx);
        self.editing = Some(NameEditing::Create(input));
        self.scroll_handle.scroll_to_item(new_row_index(self.current), ScrollStrategy::Nearest);
        cx.notify();
    }

    fn on_create_key(&mut self, _: &Entity<TextInput>, KeyNotUsed(keystroke): &KeyNotUsed, window: &mut Window, cx: &mut Context<Self>) {
        match keystroke.unparse(cx.platform_info().os).as_str() {
            "enter" | "shift-enter" => self.finish_create(window, cx),
            "escape" => self.cancel_editing(window, cx),
            _ => {}
        }
    }

    /// Creates the item written in the input: a folder when it ends with a
    /// separator, inside the folders before it, which are created when missing.
    /// Then the folder holding it is opened, with the item as the current one.
    fn finish_create(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(NameEditing::Create(input)) = self.editing.take() else { return };
        window.focus(&self.focus_handle, cx);
        cx.notify();

        let text = input.read(cx).text().to_string();
        let Some((fragments, is_dir)) = path_fragments(&text) else { return };
        let folder_path = self.tab.read(cx).path();
        let folder = self.folder.folder().map(|folder| folder.downgrade());
        let tab = self.tab.downgrade();
        cx.spawn(async move |_, cx| {
            let create = FileOp::Create { folder: folder_path.clone(), fragments: fragments.clone(), is_dir };
            let mut results = cx.update(|cx| daemon::file_ops(vec![create], cx));
            if let Some(Err(e)) = results.next().await {
                log::error!("Could not create {text}: {e}");
                cx.toast(Toast::error(format!("Could not create {text}")).details(e.to_string()));
                return;
            }
            // path_fragments never gives an empty list
            let Some((name, parents)) = fragments.split_last() else { return };
            let containing = parents.iter().fold(folder_path.clone(), |path, fragment| path.join(fragment));
            let stays = containing == folder_path;
            if stays {
                // Selected before the reload, the name would fall back to the first item
                reload(folder, cx).await;
            }
            let _ = tab.update(cx, |tab, cx| {
                // The tab may have moved elsewhere while creating
                if tab.path() != folder_path {
                    return;
                }
                if stays {
                    tab.select(Some(name.clone()), cx);
                } else {
                    tab.navigate_to_item(containing, Some(name.clone()), cx);
                }
            });
        }).detach();
    }

    /// Replaces as asked, after a confirmation if the replacement uses groups
    /// the search doesn't have.
    fn on_replace_requested(&mut self, _: &Entity<Search>, request: &ReplaceRequested, window: &mut Window, cx: &mut Context<Self>) {
        let missing = self.filter.matcher().missing_groups(&request.replacement);
        if missing.is_empty() {
            self.replace(&request.replacement, request.all, cx);
            return;
        }
        let message = format!(
            "The search has no group {}: it becomes empty text. A group's name takes every letter, \
            digit and _ after $, so $1_ is the group \"1_\": write ${{1}}_ for the group 1 followed by _.",
            missing.join(", "),
        );
        let view = cx.entity().downgrade();
        let (replacement, all) = (request.replacement.clone(), request.all);
        show_confirm_dialog("Replace with missing groups?", message, move |_, cx| {
            let _ = view.update(cx, |this, cx| this.replace(&replacement, all, cx));
        }, window, cx);
    }

    /// Replaces the search's matches in the current item's name, then moves to
    /// the next item; with `all`, in every shown item's name.
    fn replace(&mut self, replacement: &str, all: bool, cx: &mut Context<Self>) {
        let matcher = self.filter.matcher();
        let items = self.items.read(cx);
        let targets: Vec<&QuickItem> = if all {
            items.iter().collect()
        } else {
            self.current.and_then(|idx| items.get(idx)).into_iter().collect()
        };
        let mut renames: Vec<(PathBuf, String)> = targets.into_iter()
            .map(|item| (item.path.clone(), matcher.replace(&item.file_name(), replacement)))
            .collect();
        // Two items ending with the same name: neither is renamed
        let mut seen = std::collections::HashMap::new();
        for (_, name) in &renames {
            *seen.entry(name.clone()).or_insert(0) += 1;
        }
        let total = renames.len();
        let mut clashes = Vec::new();
        renames.retain(|(from, name)| {
            let unique = seen.get(name) == Some(&1);
            if !unique {
                log::warn!("Not renaming {}: another item would be named {name} too", from.display());
                clashes.push((item_name(from), format!("another item would be named {name} too")));
            }
            unique
        });
        if let Some(toast) = failures_toast(&clashes, total, |items| format!("Not renaming {items}")) {
            cx.toast(toast);
        }

        if !all && let Some(next) = self.current.map(|idx| idx + 1) && next < self.items.read(cx).len() {
            self.select_index(next, cx);
        }
        self.send_renames(renames, false, cx);
    }

    /// Asks the daemon for the renames and reads the folder again after the last answer.
    /// Invalid or unchanged names are skipped. With `select_renamed`, a renamed
    /// item that is still the current one stays so under its new name.
    fn send_renames(&self, renames: Vec<(PathBuf, String)>, select_renamed: bool, cx: &mut Context<Self>) {
        let renames: Vec<(PathBuf, PathBuf, String)> = renames.into_iter()
            .filter(|(_, name)| is_valid_name(name))
            .map(|(from, name)| (from.with_file_name(&name), from, name))
            .filter(|(to, from, _)| to != from)
            .collect();
        let folder = self.folder.folder().map(|folder| folder.downgrade());
        let tab = self.tab.downgrade();
        cx.spawn(async move |view, cx| {
            let total = renames.len();
            let ops = renames.iter()
                .map(|(to, from, _)| FileOp::Move { from: from.clone(), to: to.clone(), overwrite: false })
                .collect();
            let mut results = cx.update(|cx| daemon::file_ops(ops, cx));
            let mut failures = Vec::new();
            for (to, from, new_name) in renames {
                let Some(result) = results.next().await else { break };
                match result {
                    Ok(()) if select_renamed => {
                        let old_name = from.file_name().map(|name| name.to_string_lossy().into_owned());
                        // Selecting a name the list doesn't have yet would fall back to the first item
                        let _ = view.update(cx, |this, cx| this.items.update(cx, |items, _| {
                            if let Some(item) = items.iter_mut().find(|item| item.path == from) {
                                item.path = to;
                            }
                        }));
                        let _ = tab.update(cx, |tab, cx| {
                            if tab.selected() == old_name {
                                tab.select(Some(new_name), cx);
                            }
                        });
                    }
                    Ok(()) => {}
                    Err(e) => {
                        log::error!("Could not rename {}: {e}", from.display());
                        failures.push((item_name(&from), e.to_string()));
                    }
                }
            }
            if let Some(toast) = failures_toast(&failures, total, |items| format!("Could not rename {items}")) {
                cx.toast(toast);
            }
            reload(folder, cx).await;
        }).detach();
    }

    fn close_search(&mut self, cx: &mut Context<Self>) {
        if self.search.take().is_none() {
            return;
        }
        self.filter = SearchQuery::default();
        self.rebuild_items(cx);
    }
}

impl Focusable for CurrentFolder {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus_handle.clone()
    }
}

impl Render for CurrentFolder {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = *cx.theme();
        let view = cx.entity();
        let selection = self.tab.read(cx).selection().clone();
        let folder = self.folder.folder().map(|folder| folder.read(cx));
        let is_loading = folder.is_some_and(|folder| matches!(folder.content(), FolderContent::Loading));
        // Hidden items and the search's filter leave a loaded folder empty too
        let is_empty = folder.is_some_and(|folder| matches!(folder.content(), FolderContent::Loaded(_)))
            && self.items.read(cx).is_empty();
        let error = folder.and_then(|folder| folder.error()).map(|e| e.to_string());
        let highlight = self.search.as_ref()
            .filter(|search| search.read(cx).is_replacing())
            .map(|_| self.filter.matcher());

        div()
            .key_context(KEY_CONTEXT)
            .track_focus(&self.focus_handle)
            .on_action(cx.listener(Self::select_next))
            .on_action(cx.listener(Self::select_prev))
            .on_action(cx.listener(Self::go_top))
            .on_action(cx.listener(Self::go_bottom))
            .on_action(cx.listener(Self::go_parent))
            .on_action(cx.listener(Self::go_root))
            .on_action(cx.listener(Self::scroll_half_page_down))
            .on_action(cx.listener(Self::scroll_half_page_up))
            .on_action(cx.listener(Self::enter))
            .on_action(cx.listener(Self::open))
            .on_action(cx.listener(Self::open_with))
            .on_action(cx.listener(Self::execute))
            .on_action(cx.listener(Self::jump_back))
            .on_action(cx.listener(Self::jump_forward))
            .on_action(cx.listener(Self::toggle_selection))
            .on_action(cx.listener(Self::select_all))
            .on_action(cx.listener(Self::clear_selection))
            .on_action(cx.listener(Self::sort_by))
            .on_action(cx.listener(Self::toggle_sort_reverse))
            .on_action(cx.listener(Self::toggle_directories_first))
            .on_action(cx.listener(Self::refresh_folder))
            .on_action(cx.listener(Self::yank_path))
            .on_action(cx.listener(Self::add_item_marker))
            .on_action(cx.listener(Self::delete))
            .on_action(cx.listener(Self::cut_items))
            .on_action(cx.listener(Self::copy_items))
            .on_action(cx.listener(Self::paste))
            .on_action(cx.listener(Self::clear_clipboard))
            .on_action(cx.listener(Self::open_search))
            .on_action(cx.listener(Self::rename))
            .on_action(cx.listener(Self::create))
            .on_action(cx.listener(Self::go_config))
            .on_drag_move(cx.listener(Self::on_drag_move::<FileDragPaths>))
            .on_drag_move(cx.listener(Self::on_drag_move::<ExternalPaths>))
            .map(|el| receive_drops(el, cx.listener(|this, paths: &[PathBuf], window, cx| {
                let destination = this.tab.read(cx).path();
                cx.emit(ItemsDropped::new(paths.to_vec(), destination, window));
            })))
            .flex()
            .flex_col()
            .flex_grow(2.0)
            .flex_basis(px(0.0))
            .children(self.search.clone())
            .when(is_loading, |el| el.child(div().py_1().child(spinner("cur_folder_loading"))))
            .when(
                is_empty,
                |el| el.child(
                    div().font_weight(FontWeight::BOLD).child("Empty")
                )
            )
            .when_some(error, |el, err| {
                el.child(
                    div()
                        .bg(theme.marker_background)
                        .child(err)
                )
            })
            .child(
                item_list("cur_files", self.items.clone())
                    .current(self.current)
                    .selection(selection)
                    .clipboard(cx.state().clipboard.read(cx).clone())
                    .relative_numbers(*cx.state().relative_numbers.read(cx))
                    .columns(*cx.state().show_size.read(cx), *cx.state().show_date.read(cx))
                    .editing(self.editing.clone())
                    .highlight(highlight)
                    .track_scroll(&self.scroll_handle)
                    .on_drag_started({
                        let view = view.clone();
                        move |index, _, cx| view.update(cx, |this, cx| this.select_index(index, cx))
                    })
                    .on_drag_hover({
                        let view = view.clone();
                        move |folder, window, cx| view.update(cx, |this, cx| this.on_drag_hover(folder, window, cx))
                    })
                    .on_drop_into_folder({
                        let view = view.clone();
                        move |evt, window, cx| view.update(cx, |_, cx| cx.emit(ItemsDropped::new(evt.paths, evt.folder, window)))
                    })
                    .on_item_right_clicked({
                        let view = view.clone();
                        move |evt, window, cx| view.update(cx, |this, cx| this.right_click_item(evt, window, cx))
                    })
                    .on_item_clicked(move |evt, window, cx| view.update(cx, |this, cx| this.click_item(evt, window, cx)))
            )
    }
}

/// Reads the folder again once its operations are done, if a panel still shows it.
async fn reload(folder: Option<WeakEntity<Folder>>, cx: &mut AsyncApp) {
    if let Some(folder) = folder.and_then(|folder| folder.upgrade()) {
        cx.update(|cx| reload_folder(&folder, cx)).await;
    }
}

/// The fragments of a path written by the user, and whether it names a folder:
/// it does when it ends with a separator. `None` when nothing is written.
fn path_fragments(text: &str) -> Option<(Vec<String>, bool)> {
    let (text, is_dir) = match text.strip_suffix(std::path::is_separator) {
        Some(text) => (text, true),
        None => (text, false),
    };
    if text.is_empty() {
        return None;
    }
    Some((text.split(std::path::is_separator).map(String::from).collect(), is_dir))
}

/// Whether `name` can be an item's name inside a folder.
fn is_valid_name(name: &str) -> bool {
    !name.is_empty() && name != "." && name != ".." && !name.contains(std::path::is_separator)
}

/// Opens `path` with the application `with`, or the system's default one.
fn open_path(path: &Path, with: Option<String>, cx: &mut App) {
    let result = match with {
        Some(app) => open::with_detached(path, app),
        None => open::that_detached(path),
    };
    if let Err(e) = result {
        log::error!("Could not open {}: {}", path.display(), e);
        cx.toast(Toast::error(format!("Could not open {}", item_name(path))).details(e.to_string()));
    }
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;
    use gpui::{TestAppContext, point};
    use crate::features::tabs::TabExtension;
    use crate::test_support::init_app;
    use super::*;

    #[gpui::test]
    fn right_click_never_changes_the_selection(cx: &mut TestAppContext) {
        init_app(&[("/one", &["a", "b", "c"])], cx);
        let tab = cx.update(|cx| cx.get_cur_tab());
        let view = cx.new(|cx| CurrentFolder::new(tab.clone(), cx));
        cx.run_until_parked();
        let cx = cx.add_empty_window();
        for selected in [&[][..], &["a", "c"]] {
            let selection: BTreeSet<PathBuf> = selected.iter().map(|name| Path::new("/one").join(name)).collect();
            tab.update(cx, |tab, cx| tab.replace_selection(selection.clone(), cx));
            for (index, name) in ["a", "b", "c"].into_iter().enumerate() {
                cx.update(|window, cx| view.update(cx, |view, cx| {
                    let item = view.items.read(cx)[index].clone();
                    view.right_click_item(ItemRightClickedEvent { item, index, position: point(px(0.0), px(0.0)) }, window, cx);
                }));
                let current = cx.update(|_, cx| view.read(cx).selected_item(cx).map(|item| item.file_name().into_owned()));
                assert_eq!(current.as_deref(), Some(name));
                assert_eq!(cx.update(|_, cx| tab.read(cx).selection().clone()), selection);
            }
        }
    }
}
