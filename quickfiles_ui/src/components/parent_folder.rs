use std::path::{Path, PathBuf};
use gpui::{App, Entity, Render, ScrollStrategy, Subscription, UniformListScrollHandle, Window, div, prelude::*};
use crate::components::item_list::{item_list, set_scroll_offset};
use crate::structs::{AppState, QuickItem, TabData, TabEvent};
use crate::features::files::{load_dir, sort_items};
use crate::features::tabs::TabExtension;

pub struct ParentFolder {
    items: Entity<Vec<QuickItem>>,
    /// Position of the current folder inside `items`
    current: Option<usize>,
    tab: Option<Entity<TabData>>,
    tab_sub: Option<Subscription>,
    scroll_handle: UniformListScrollHandle,
    // pub focus_handle: FocusHandle
}

impl ParentFolder {
    pub fn new(cx: &mut App) -> Self {
        Self {
            items: cx.new(|_| vec![]),
            current: None,
            tab: None,
            tab_sub: None,
            scroll_handle: UniformListScrollHandle::new(),
            // focus_handle: cx.focus_handle()
        }
    }

    fn watch_cur_tab(&mut self, cx: &mut Context<Self>) {
        let tab = cx.get_cur_tab();
        self.tab = Some(tab.clone());
        self.on_path_changed(tab.read(cx).path(), cx);
        self.tab_sub = Some(cx.subscribe(&tab, |this: &mut ParentFolder, tab, evt, cx| {
            match evt {
                TabEvent::PathChanged => {
                    let path_opt = tab.read(cx).path();
                    this.on_path_changed(path_opt, cx);
                },
                TabEvent::SortChanged => this.on_sort_changed(cx),
                TabEvent::SelectionChanged => {}
            }
        }));
    }

    pub fn on_path_changed(&mut self, path_opt: Option<PathBuf>, cx: &mut Context<Self>) {
        let parent = path_opt.as_ref().and_then(|path| path.parent()).map(|p| p.to_path_buf());
        // Errors are not shown here: the parent is just a preview
        // and the current folder already reports them.
        let mut items = parent.as_ref()
            .and_then(|parent| load_dir(parent).ok())
            .unwrap_or_default();
        if let Some(tab) = &self.tab {
            sort_items(&mut items, &tab.read(cx).sort());
        }
        self.current = current_position(&items, path_opt.as_deref());
        self.items = cx.new(|_| items);

        // The path cache entry of the parent folder may be saved by CurrentFolder while
        // handling this same event, so it is read once every subscriber is done.
        let view = cx.entity().downgrade();
        cx.defer(move |cx| {
            let _ = view.update(cx, |this, cx| this.restore_scroll(parent, cx));
        });
        cx.notify();
    }

    /// Sorts the loaded items again, keeping the current folder visible.
    fn on_sort_changed(&mut self, cx: &mut Context<Self>) {
        let Some(tab) = self.tab.clone() else { return };
        let (order, path) = {
            let tab = tab.read(cx);
            (tab.sort(), tab.path())
        };
        self.items.update(cx, |items, _| sort_items(items, &order));
        self.current = current_position(self.items.read(cx), path.as_deref());
        if let Some(idx) = self.current {
            self.scroll_handle.scroll_to_item(idx, ScrollStrategy::Nearest);
        }
        cx.notify();
    }

    /// Restores the scroll remembered for the parent folder, then makes sure
    /// the current folder is visible.
    fn restore_scroll(&mut self, parent: Option<PathBuf>, cx: &mut Context<Self>) {
        let offset = parent.as_ref()
            .zip(self.tab.as_ref())
            .and_then(|(p, tab)| tab.read(cx).path_cache_entry(p).map(|entry| entry.scroll_offset))
            .unwrap_or_default();
        set_scroll_offset(&self.scroll_handle, offset);
        if let Some(idx) = self.current {
            self.scroll_handle.scroll_to_item(idx, ScrollStrategy::Nearest);
        }
        cx.notify();
    }
}

impl Render for ParentFolder {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let selection = cx.get_cur_tab().read(cx).selection().clone();
        
        div()
            .flex()
            .flex_col()
            .flex_grow_1()
            .child(
                item_list("parent_files", self.items.clone())
                    .current(self.current)
                    .selection(selection)
                    .track_scroll(&self.scroll_handle)
                    .on_item_clicked(
                        |evt, _, cx| {
                            if evt.item.is_dir() {
                                let tab = cx.get_cur_tab();
                                tab.update(cx, |tab, cx| tab.navigate_to(Some(evt.item.path), cx))
                            }
                        })
            )
    }
}

/// Position of the folder `path` among the items of its parent.
fn current_position(items: &[QuickItem], path: Option<&Path>) -> Option<usize> {
    let name = path?.file_name()?.to_string_lossy();
    items.iter().position(|item| item.file_name() == name)
}

pub fn parent_folder_view(cx: &mut App) -> Entity<ParentFolder> {
    cx.new(|cx| {
        let mut view = ParentFolder::new(cx);
        view.watch_cur_tab(cx);

        // check for changes in tab
        let cur_tab_id = cx.global::<AppState>().curtab.clone();
        cx.observe(&cur_tab_id, |this: &mut ParentFolder, _, cx| {
            this.watch_cur_tab(cx);
        }).detach();

        view
    })
}
