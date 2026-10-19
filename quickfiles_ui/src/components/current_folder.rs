use std::path::PathBuf;
use gpui::{Action, App, Entity, FocusHandle, Focusable, FontWeight, Render, ScrollStrategy, Subscription, UniformListScrollHandle, Window, actions, div, prelude::*, px};
use schemars::JsonSchema;
use serde::Deserialize;
use crate::colors;
use crate::components::item_list::{item_list, set_scroll_offset};
use crate::structs::{AppState, PathCacheEntry, QuickItem, TabData, TabEvent};
use crate::features::files::load_dir;
use crate::features::tabs::TabExtension;

actions!(current_folder, [Open, GoToTop, GoToBottom]);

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
);

pub const KEY_CONTEXT: &str = "CurrentFolder";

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
                    this.update_path_cache(cx);
                    let path_opt = tab.read(cx).path();
                    this.on_path_changed(path_opt, cx);
                },
                TabEvent::SelectionChanged => this.on_selection_changed(cx)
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
                Ok(items) => {
                    self.error = None;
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
                .map(|item| item.file_name.clone()),
            scroll_offset: self.scroll_handle.0.borrow().base_handle.offset().y,
        };
        tab.update(cx, |tab, _| tab.update_path_cache(path, entry));
    }

    fn on_selection_changed(&mut self, cx: &mut Context<Self>) {
        let selected = self.tab.as_ref().and_then(|tab| tab.read(cx).selected());
        let items = self.items.read(cx);
        // Selections made here are already cached: only resync on external ones
        let in_sync = self.current
            .and_then(|idx| items.get(idx))
            .map(|item| &item.file_name) == selected.as_ref();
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
            return;
        };
        let selected = tab.read(cx).selected();
        let items = self.items.read(cx);
        let found = selected
            .as_ref()
            .and_then(|name| items.iter().position(|item| &item.file_name == name));
        let idx = found.or(if items.is_empty() { None } else { Some(0) });
        let fallback_name = match found {
            Some(_) => None,
            None => Some(idx.map(|i| items[i].file_name.clone()))
        };

        self.current = idx;
        if let Some(i) = idx {
            self.scroll_handle.scroll_to_item(i, ScrollStrategy::Nearest);
        }
        if let Some(name) = fallback_name {
            tab.update(cx, |tab, cx| tab.select(name, cx));
        }
    }

    fn select_index(&mut self, idx: usize, cx: &mut Context<Self>) {
        let Some(name) = self.items.read(cx).get(idx).map(|item| item.file_name.clone()) else {
            return;
        };
        self.current = Some(idx);
        self.scroll_handle.scroll_to_item(idx, ScrollStrategy::Nearest);
        if let Some(tab) = self.tab.clone() {
            tab.update(cx, |tab, cx| tab.select(Some(name), cx));
        }
        cx.notify();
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
    
    fn go_top(&mut self, action: &GoToTop, _: &mut Window, cx: &mut Context<Self>) {
        self.select_index(0, cx);
    }

    fn go_bottom(&mut self, action: &GoToBottom, _: &mut Window, cx: &mut Context<Self>) {
        let last = self.items.read(cx).len();
        self.select_index(last-1, cx);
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

    /// Navigates into the selected folder, or opens the selected file
    /// with the system's default application.
    fn open(&mut self, _: &Open, _: &mut Window, cx: &mut Context<Self>) {
        let Some(tab) = self.tab.clone() else { return };
        let Some(item) = self.current.and_then(|idx| self.items.read(cx).get(idx).cloned()) else {
            return;
        };
        let Some(mut path) = tab.read(cx).path() else { return };
        path.push(&item.file_name);

        if item.is_dir() {
            tab.update(cx, |tab, cx| tab.navigate_to(Some(path), cx));
        } else if let Err(e) = open::that_detached(&path) {
            eprintln!("Could not open {}: {}", path.display(), e);
        }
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
        div()
            .key_context(KEY_CONTEXT)
            .track_focus(&self.focus_handle)
            .on_action(cx.listener(Self::select_next))
            .on_action(cx.listener(Self::select_prev))
            .on_action(cx.listener(Self::go_top))
            .on_action(cx.listener(Self::go_bottom))
            .on_action(cx.listener(Self::go_parent))
            .on_action(cx.listener(Self::open))
            .on_action(cx.listener(Self::jump_back))
            .on_action(cx.listener(Self::jump_forward))
            .flex()
            .flex_col()
            .flex_grow(1.0)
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
                    .track_scroll(&self.scroll_handle)
                    .on_item_clicked(
                        move |evt, _, cx| {
                            if evt.item.is_dir() {
                                let tab = cx.get_cur_tab();
                                tab.update(cx, |tab, cx| {
                                    // I'm unwrapping because if an item in the current folder has been clicked,
                                    // it means that the current tab path must exist.
                                    let mut path = tab.path.clone().unwrap();
                                    path.push(evt.item.file_name);
                                    tab.navigate_to(Some(path), cx);
                                })
                            } else {
                                view.update(cx, |this, cx| this.select_index(evt.index, cx));
                            }
                        })
            )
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

        view
    })
}
