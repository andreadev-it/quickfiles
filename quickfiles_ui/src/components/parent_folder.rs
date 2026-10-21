use std::path::Path;
use gpui::{App, Entity, Render, ScrollStrategy, Subscription, UniformListScrollHandle, Window, div, prelude::*};
use crate::components::item_list::{item_list, set_scroll_offset};
use quickfiles_core::files::QuickItem;
use crate::structs::{AppState, Folder, TabData, TabEvent, load_folder};
use crate::features::files::sort_items;
use crate::features::tabs::TabExtension;

pub struct ParentFolder {
    /// The parent of the tab's folder, with the subscription redrawing the
    /// items when it changes. A root has no parent: the panel stays empty
    parent: Option<(Entity<Folder>, Subscription)>,
    /// The items of `parent` sorted by the tab's order: a view of the folder,
    /// rebuilt when it or the order changes
    items: Entity<Vec<QuickItem>>,
    /// Position of the current folder inside `items`
    current: Option<usize>,
    tab: Entity<TabData>,
    tab_sub: Subscription,
    scroll_handle: UniformListScrollHandle,
    // pub focus_handle: FocusHandle
}

impl ParentFolder {
    /// Shows the parent folder of the current tab.
    pub fn new(cx: &mut Context<Self>) -> Self {
        let tab = cx.get_cur_tab();
        let mut view = Self {
            parent: None,
            items: cx.new(|_| vec![]),
            current: None,
            tab_sub: cx.subscribe(&tab, Self::on_tab_event),
            tab,
            scroll_handle: UniformListScrollHandle::new(),
            // focus_handle: cx.focus_handle()
        };
        view.on_path_changed(cx);
        view
    }

    fn watch_cur_tab(&mut self, cx: &mut Context<Self>) {
        self.tab = cx.get_cur_tab();
        self.tab_sub = cx.subscribe(&self.tab, Self::on_tab_event);
        self.on_path_changed(cx);
    }

    fn on_tab_event(&mut self, _: Entity<TabData>, evt: &TabEvent, cx: &mut Context<Self>) {
        match evt {
            TabEvent::PathChanged => self.on_path_changed(cx),
            TabEvent::SortChanged => self.rebuild_items(cx),
            TabEvent::SelectionChanged => {}
        }
    }

    /// Loads the parent of the tab's folder.
    fn on_path_changed(&mut self, cx: &mut Context<Self>) {
        let path = self.tab.read(cx).path();
        self.parent = path.parent().map(|parent| {
            let folder = load_folder(parent.to_path_buf(), cx);
            let subscription = cx.observe(&folder, |this, _, cx| this.rebuild_items(cx));
            (folder, subscription)
        });
        self.rebuild_items(cx);

        // The path cache entry of the parent folder may be saved by CurrentFolder while
        // handling this same event, so it is read once every subscriber is done.
        let view = cx.entity().downgrade();
        cx.defer(move |cx| {
            let _ = view.update(cx, |this, cx| this.restore_scroll(cx));
        });
    }

    /// Rebuilds `items` from the parent folder in the tab's order, keeping the
    /// current folder visible. Errors are not shown here: the parent is just a
    /// preview and the current folder already reports them.
    fn rebuild_items(&mut self, cx: &mut Context<Self>) {
        let mut items = self.parent.as_ref()
            .map(|(folder, _)| folder.read(cx).items().to_vec())
            .unwrap_or_default();
        let tab = self.tab.read(cx);
        sort_items(&mut items, &tab.sort());
        self.current = current_position(&items, &tab.path());
        self.items.update(cx, |current, _| *current = items);
        if let Some(idx) = self.current {
            self.scroll_handle.scroll_to_item(idx, ScrollStrategy::Nearest);
        }
        cx.notify();
    }

    /// Restores the scroll remembered for the parent folder, then makes sure
    /// the current folder is visible.
    fn restore_scroll(&mut self, cx: &mut Context<Self>) {
        let offset = self.parent.as_ref()
            .and_then(|(folder, _)| self.tab.read(cx).path_cache_entry(folder.read(cx).path()))
            .map(|entry| entry.scroll_offset)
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
                                tab.update(cx, |tab, cx| tab.navigate_to(evt.item.path, cx))
                            }
                        })
            )
    }
}

/// Position of the folder `path` among the items of its parent.
fn current_position(items: &[QuickItem], path: &Path) -> Option<usize> {
    let name = path.file_name()?.to_string_lossy();
    items.iter().position(|item| item.file_name() == name)
}

pub fn parent_folder_view(cx: &mut App) -> Entity<ParentFolder> {
    cx.new(|cx| {
        let view = ParentFolder::new(cx);

        // check for changes in tab
        let cur_tab_id = cx.global::<AppState>().curtab.clone();
        cx.observe(&cur_tab_id, |this: &mut ParentFolder, _, cx| {
            this.watch_cur_tab(cx);
        }).detach();

        view
    })
}
