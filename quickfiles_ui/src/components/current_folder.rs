use std::path::{Path, PathBuf};
use gpui::{Action, App, Entity, EventEmitter, FocusHandle, Focusable, FontWeight, Render, ScrollStrategy, Subscription, UniformListScrollHandle, Window, actions, div, prelude::*, px};
use quickfiles_core::config::SortKey;
use schemars::JsonSchema;
use serde::Deserialize;
use crate::colors;
use crate::components::item_list::{item_list, scroll_by_rows, set_scroll_offset, visible_rows};
use crate::structs::{AppState, PathCacheEntry, QuickItem, TabData, TabEvent};
use crate::features::files::{load_dir, sort_items};
use crate::features::tabs::TabExtension;

actions!(current_folder, [Enter, GoToTop, GoToBottom, ScrollHalfPageDown, ScrollHalfPageUp, ClearSelection, ToggleSortReverse, ToggleDirectoriesFirst, RefreshFolder]);

/// Opens the selected item, file or folder, with `with` (an application name
/// or command) or, when missing, with the system's default application.
#[derive(Clone, PartialEq, Deserialize, JsonSchema, Action)]
#[action(namespace = current_folder)]
pub struct Open {
    #[serde(default)]
    pub with: Option<String>,
}

/// Which items of the folder `SelectAll` selects.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize, JsonSchema)]
#[serde(rename_all = "lowercase")]
pub enum SelectionKind {
    #[default]
    All,
    Files,
    Folders,
}

/// Replaces the selection with the items of the folder of the given `kind`.
#[derive(Clone, PartialEq, Deserialize, JsonSchema, Action)]
#[action(namespace = current_folder)]
pub struct SelectAll {
    #[serde(default)]
    pub kind: SelectionKind,
}

/// Sorts the items of every panel of the tab by `key`.
#[derive(Clone, PartialEq, Deserialize, JsonSchema, Action)]
#[action(namespace = current_folder)]
pub struct SortBy {
    pub key: SortKey,
}

/// Declares actions taking a `count`, how many times to move (1 when omitted).
macro_rules! counted_actions {
    ($($(#[$doc:meta])* $name:ident),* $(,)?) => {$(
        $(#[$doc])*
        #[derive(Clone, PartialEq, Deserialize, JsonSchema, Action)]
        #[action(namespace = current_folder)]
        pub struct $name {
            #[serde(default = "one")]
            pub count: usize,
        }
    )*};
}

fn one() -> usize {
    1
}

counted_actions!(
    /// Selects the item `count` rows below
    SelectNext,
    /// Selects the item `count` rows above
    SelectPrev,
    /// Goes up `count` folders
    GoToParent,
    /// Goes back `count` entries in the jump list
    JumpBack,
    /// Goes forward `count` entries in the jump list
    JumpForward,
    /// Toggles the selection of `count` items from the current one, then moves past them
    ToggleSelection,
);

pub const KEY_CONTEXT: &str = "CurrentFolder";

/// Emitted when the selected item may have changed.
pub struct SelectedItemChanged(pub Option<QuickItem>);

pub struct CurrentFolder {
    /// Path whose content is currently loaded in `items`
    path: Option<PathBuf>,
    items: Entity<Vec<QuickItem>>,
    /// Cached position of the tab's selected item inside `items`.
    /// It must always be kept in sync with `TabData::selected`.
    current: Option<usize>,
    error: Option<String>,
    tab: Option<Entity<TabData>>,
    tab_sub: Option<Subscription>,
    scroll_handle: UniformListScrollHandle,
    pub focus_handle: FocusHandle
}

impl EventEmitter<SelectedItemChanged> for CurrentFolder {}

impl CurrentFolder {
    pub fn new(cx: &mut App) -> Self {
        Self {
            path: None,
            items: cx.new(|_| vec![]),
            current: None,
            error: None,
            tab: None,
            tab_sub: None,
            scroll_handle: UniformListScrollHandle::new(),
            focus_handle: cx.focus_handle()
        }
    }

    // Follows the current tab: loads its path and subscribes to its events.
    // Replacing the subscription drops the one on the previous tab.
    fn watch_cur_tab(&mut self, cx: &mut Context<Self>) {
        // remember where we were in the tab we are leaving
        self.update_path_cache(cx);
        let tab = cx.get_cur_tab();
        self.tab = Some(tab.clone());
        self.on_path_changed(tab.read(cx).path(), cx);
        self.tab_sub = Some(cx.subscribe(&tab, |this: &mut CurrentFolder, tab, evt, cx| {
            match evt {
                TabEvent::PathChanged => {
                    let keep_selection = cx.global::<AppState>().config.read(cx).selection.keep_across_folders;
                    if !keep_selection {
                        tab.update(cx, |tab, cx| tab.clear_selection(cx));
                    }
                    this.update_path_cache(cx);
                    let path_opt = tab.read(cx).path();
                    this.on_path_changed(path_opt, cx);
                },
                TabEvent::SelectionChanged => this.on_selection_changed(cx),
                TabEvent::SortChanged => this.on_sort_changed(cx)
            }
        }));
    }

    pub fn on_path_changed(&mut self, path_opt: Option<PathBuf>, cx: &mut Context<Self>) {
        let items = match path_opt.clone() {
            None => {
                self.error = None;
                vec![]
            },
            Some(path) => match load_dir(&path) {
                Ok(mut items) => {
                    self.error = None;
                    if let Some(tab) = &self.tab {
                        sort_items(&mut items, &tab.read(cx).sort());
                    }
                    items
                },
                Err(e) => {
                    self.error = Some(e.to_string());
                    vec![]
                }
            }
        };
        self.items = cx.new(|_| items);

        // Restore the scroll of the folder; sync_selection then scrolls
        // only if the selected item is not visible.
        let offset = path_opt.as_ref()
            .zip(self.tab.as_ref())
            .and_then(|(p, tab)| tab.read(cx).path_cache_entry(p).map(|entry| entry.scroll_offset))
            .unwrap_or_default();
        set_scroll_offset(&self.scroll_handle, offset);
        self.path = path_opt;

        self.sync_selection(cx);
        cx.notify();
    }

    /// Saves selection and scroll of the loaded folder in the tab's path cache.
    fn update_path_cache(&self, cx: &mut Context<Self>) {
        let (Some(tab), Some(path)) = (self.tab.clone(), self.path.clone()) else {
            return;
        };
        let entry = PathCacheEntry {
            selected: self.current
                .and_then(|idx| self.items.read(cx).get(idx))
                .map(|item| item.file_name().into_owned()),
            scroll_offset: self.scroll_handle.0.borrow().base_handle.offset().y,
        };
        tab.update(cx, |tab, _| tab.update_path_cache(path, entry));
    }

    /// Sorts the loaded items again; the selected item is kept by name.
    fn on_sort_changed(&mut self, cx: &mut Context<Self>) {
        let Some(order) = self.tab.as_ref().map(|tab| tab.read(cx).sort()) else { return };
        self.items.update(cx, |items, _| sort_items(items, &order));
        self.sync_selection(cx);
        cx.notify();
    }

    fn on_selection_changed(&mut self, cx: &mut Context<Self>) {
        let selected = self.tab.as_ref().and_then(|tab| tab.read(cx).selected());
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
        let Some(tab) = self.tab.clone() else {
            self.current = None;
            self.emit_selected_item(cx);
            return;
        };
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
        let Some(name) = self.items.read(cx).get(idx).map(|item| item.file_name().into_owned()) else {
            return;
        };
        self.current = Some(idx);
        self.scroll_handle.scroll_to_item(idx, ScrollStrategy::Nearest);
        if let Some(tab) = self.tab.clone() {
            tab.update(cx, |tab, cx| tab.select(Some(name), cx));
        }
        self.emit_selected_item(cx);
        cx.notify();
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
        self.select_index(last-1, cx);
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
        let Some(tab) = self.tab.clone() else { return };
        tab.update(cx, |tab, cx| {
            // A single navigation, stopping at the root: navigate_to selects
            // the folder we came from
            let ancestor = tab.path.as_ref()
                .and_then(|p| p.ancestors().skip(1).take(action.count).last())
                .map(|p| p.to_path_buf());
            if ancestor.is_some() {
                tab.navigate_to(ancestor, cx);
            }
        });
    }

    fn jump_back(&mut self, action: &JumpBack, _: &mut Window, cx: &mut Context<Self>) {
        if let Some(tab) = self.tab.clone() {
            tab.update(cx, |tab, cx| tab.jump_back(action.count, cx));
        }
    }

    fn jump_forward(&mut self, action: &JumpForward, _: &mut Window, cx: &mut Context<Self>) {
        if let Some(tab) = self.tab.clone() {
            tab.update(cx, |tab, cx| tab.jump_forward(action.count, cx));
        }
    }

    fn toggle_selection(&mut self, action: &ToggleSelection, _: &mut Window, cx: &mut Context<Self>) {
        let (Some(tab), Some(idx)) = (self.tab.clone(), self.current) else { return };
        let items = self.items.read(cx);
        let paths: Vec<PathBuf> = items.iter().skip(idx).take(action.count).map(|item| item.path.clone()).collect();
        let last = items.len().saturating_sub(1);
        tab.update(cx, |tab, cx| {
            for path in paths {
                tab.toggle_in_selection(path, cx);
            }
        });
        self.select_index(idx.saturating_add(action.count).min(last), cx);
    }

    fn select_all(&mut self, action: &SelectAll, _: &mut Window, cx: &mut Context<Self>) {
        let Some(tab) = self.tab.clone() else { return };
        let paths = self.items.read(cx)
            .iter()
            .filter(|item| match action.kind {
                SelectionKind::All => true,
                SelectionKind::Files => !item.is_dir(),
                SelectionKind::Folders => item.is_dir(),
            })
            .map(|item| item.path.clone())
            .collect();
        tab.update(cx, |tab, cx| tab.replace_selection(paths, cx));
        cx.notify();
    }

    fn clear_selection(&mut self, _: &ClearSelection, _: &mut Window, cx: &mut Context<Self>) {
        if let Some(tab) = self.tab.clone() {
            tab.update(cx, |tab, cx| tab.clear_selection(cx));
        }
        cx.notify();
    }

    fn sort_by(&mut self, action: &SortBy, _: &mut Window, cx: &mut Context<Self>) {
        if let Some(tab) = self.tab.clone() {
            tab.update(cx, |tab, cx| tab.sort_by(action.key, cx));
        }
    }

    fn toggle_sort_reverse(&mut self, _: &ToggleSortReverse, _: &mut Window, cx: &mut Context<Self>) {
        if let Some(tab) = self.tab.clone() {
            tab.update(cx, |tab, cx| tab.toggle_sort_reverse(cx));
        }
    }

    fn toggle_directories_first(&mut self, _: &ToggleDirectoriesFirst, _: &mut Window, cx: &mut Context<Self>) {
        if let Some(tab) = self.tab.clone() {
            tab.update(cx, |tab, cx| tab.toggle_directories_first(cx));
        }
    }

    /// Reads the current folder again from disk, keeping selection and scroll.
    fn refresh_folder(&mut self, _: &RefreshFolder, _: &mut Window, cx: &mut Context<Self>) {
        self.update_path_cache(cx);
        self.on_path_changed(self.path.clone(), cx);
    }

    /// Navigates into the selected folder, or opens the selected file
    /// with the system's default application.
    fn enter(&mut self, _: &Enter, _: &mut Window, cx: &mut Context<Self>) {
        let Some(item) = self.selected_item(cx) else { return };
        if item.is_dir() {
            if let Some(tab) = self.tab.clone() {
                tab.update(cx, |tab, cx| tab.navigate_to(Some(item.path), cx));
            }
        } else {
            open_path(&item.path, None);
        }
    }

    fn open(&mut self, action: &Open, _: &mut Window, cx: &mut Context<Self>) {
        if let Some(item) = self.selected_item(cx) {
            open_path(&item.path, action.with.clone());
        }
    }

    pub fn selected_item(&self, cx: &App) -> Option<QuickItem> {
        self.current.and_then(|idx| self.items.read(cx).get(idx).cloned())
    }
}

impl Focusable for CurrentFolder {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus_handle.clone()
    }
}

impl Render for CurrentFolder {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let view = cx.entity();
        let selection = cx.get_cur_tab().read(cx).selection().clone();
        
        div()
            .key_context(KEY_CONTEXT)
            .track_focus(&self.focus_handle)
            .on_action(cx.listener(Self::select_next))
            .on_action(cx.listener(Self::select_prev))
            .on_action(cx.listener(Self::go_top))
            .on_action(cx.listener(Self::go_bottom))
            .on_action(cx.listener(Self::go_parent))
            .on_action(cx.listener(Self::scroll_half_page_down))
            .on_action(cx.listener(Self::scroll_half_page_up))
            .on_action(cx.listener(Self::enter))
            .on_action(cx.listener(Self::open))
            .on_action(cx.listener(Self::jump_back))
            .on_action(cx.listener(Self::jump_forward))
            .on_action(cx.listener(Self::toggle_selection))
            .on_action(cx.listener(Self::select_all))
            .on_action(cx.listener(Self::clear_selection))
            .on_action(cx.listener(Self::sort_by))
            .on_action(cx.listener(Self::toggle_sort_reverse))
            .on_action(cx.listener(Self::toggle_directories_first))
            .on_action(cx.listener(Self::refresh_folder))
            .flex()
            .flex_col()
            .flex_grow(2.0)
            .flex_basis(px(0.0))
            .when(
                self.error.is_none() && self.items.read(cx).is_empty(),
                |el| el.child(
                    div().font_weight(FontWeight::BOLD).child("This folder is empty")
                )
            )
            .when_some(self.error.clone(), |el, err| {
                el.child(
                    div()
                        .bg(colors::BACKGROUND_MARK)
                        .child(err)
                )
            })
            .child(
                item_list("cur_files", self.items.clone())
                    .current(self.current)
                    .selection(selection)
                    .relative_numbers(*cx.global::<AppState>().relative_numbers.read(cx))
                    .track_scroll(&self.scroll_handle)
                    .on_item_clicked(
                        move |evt, _, cx| {
                            if evt.item.is_dir() {
                                let tab = cx.get_cur_tab();
                                tab.update(cx, |tab, cx| tab.navigate_to(Some(evt.item.path), cx))
                            } else {
                                view.update(cx, |this, cx| this.select_index(evt.index, cx));
                            }
                        })
            )
    }
}

/// Opens `path` with the application `with`, or the system's default one.
fn open_path(path: &Path, with: Option<String>) {
    let result = match with {
        Some(app) => open::with_detached(path, app),
        None => open::that_detached(path),
    };
    if let Err(e) = result {
        eprintln!("Could not open {}: {}", path.display(), e);
    }
}

pub fn current_folder_view(cx: &mut App) -> Entity<CurrentFolder> {
    cx.new(|cx| {
        let mut view = CurrentFolder::new(cx);
        view.watch_cur_tab(cx);

        // check for changes in tab
        let cur_tab_id = cx.global::<AppState>().curtab.clone();
        cx.observe(&cur_tab_id, |this: &mut CurrentFolder, _, cx| {
            this.watch_cur_tab(cx);
        }).detach();

        let relative_numbers = cx.global::<AppState>().relative_numbers.clone();
        cx.observe(&relative_numbers, |_, _, cx| cx.notify()).detach();

        view
    })
}
