use std::path::{Path, PathBuf};
use gpui::{Entity, EventEmitter, Render, ScrollStrategy, Subscription, UniformListScrollHandle, Window, div, prelude::*};
use crate::components::item_list::{item_list, set_scroll_offset};
use quickfiles_core::files::QuickItem;
use crate::structs::{FolderContent, FolderEvent, FolderPanel, ShownFolder, ShownFolderEvent, StateExtension, TabData, TabEvent};
use crate::features::files::sort_items;
use crate::features::transfer::{ItemsDropped, receive_drops};

pub struct ParentFolder {
    // A root has no parent: the panel stays empty
    parent: ShownFolder,
    items: Entity<Vec<QuickItem>>,
    current: Option<usize>,
    tab: Entity<TabData>,
    tab_sub: Subscription,
    scroll_handle: UniformListScrollHandle,
}

impl EventEmitter<ItemsDropped> for ParentFolder {}

impl ParentFolder {
    pub fn new(tab: Entity<TabData>, cx: &mut Context<Self>) -> Self {
        let clipboard = cx.state().clipboard.clone();
        cx.observe(&clipboard, |_, _, cx| cx.notify()).detach();
        let show_hidden = cx.state().show_hidden.clone();
        cx.observe(&show_hidden, |this, _, cx| this.rebuild_items(cx)).detach();
        let mut view = Self {
            parent: ShownFolder::default(),
            items: cx.new(|_| vec![]),
            current: None,
            tab_sub: cx.subscribe(&tab, Self::on_tab_event),
            tab,
            scroll_handle: UniformListScrollHandle::new(),
        };
        view.on_path_changed(cx);
        view
    }

    pub fn set_tab(&mut self, tab: Entity<TabData>, cx: &mut Context<Self>) {
        self.tab = tab;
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

    fn on_path_changed(&mut self, cx: &mut Context<Self>) {
        let parent = self.tab.read(cx).path().parent().map(|parent| parent.to_path_buf());
        ShownFolder::show(self, parent, false, cx);
        // The parent may be the same, with another current folder in it
        self.rebuild_items(cx);
    }

    fn rebuild_items(&mut self, cx: &mut Context<Self>) {
        // A failed folder has no items: the errors are reported by the current folder
        let mut items = self.parent.folder()
            .map(|folder| folder.read(cx).items().to_vec())
            .unwrap_or_default();
        let tab = self.tab.read(cx);
        let path = tab.path();
        // The current folder stays visible, even if hidden
        if !*cx.state().show_hidden.read(cx) {
            items.retain(|item| !item.hidden || item.path == path);
        }
        sort_items(&mut items, &tab.sort());
        self.current = current_position(&items, &path);
        self.items.update(cx, |current, _| *current = items);
        if let Some(idx) = self.current {
            self.scroll_handle.scroll_to_item(idx, ScrollStrategy::Nearest);
        }
        cx.notify();
    }

    /// Restores the scroll remembered for the parent folder, then makes sure
    /// the current folder is visible.
    fn restore_scroll(&mut self, cx: &mut Context<Self>) {
        let offset = self.parent.folder()
            .and_then(|folder| self.tab.read(cx).path_cache_entry(folder.read(cx).path()))
            .map(|entry| entry.scroll_offset)
            .unwrap_or_default();
        set_scroll_offset(&self.scroll_handle, offset);
        if let Some(idx) = self.current {
            self.scroll_handle.scroll_to_item(idx, ScrollStrategy::Nearest);
        }
        cx.notify();
    }
}

impl FolderPanel for ParentFolder {
    fn shown_folder(&mut self) -> &mut ShownFolder {
        &mut self.parent
    }

    fn on_shown_folder_event(&mut self, event: ShownFolderEvent, cx: &mut Context<Self>) {
        self.rebuild_items(cx);
        let content_arrived = match event {
            ShownFolderEvent::Replaced => self.parent.folder()
                .is_some_and(|folder| !matches!(folder.read(cx).content(), FolderContent::Loading)),
            ShownFolderEvent::Folder(FolderEvent::Loaded) => true,
            ShownFolderEvent::Folder(FolderEvent::Changed) => false,
        };
        if content_arrived {
            self.restore_scroll(cx);
        }
    }
}

impl Render for ParentFolder {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let selection = self.tab.read(cx).selection().clone();
        let tab = self.tab.clone();
        let destination = self.parent.folder().map(|folder| folder.read(cx).path().to_path_buf());

        div()
            .flex()
            .flex_col()
            .flex_grow_1()
            .when_some(destination, |el, destination| receive_drops(el, cx.listener(move |_, paths: &[PathBuf], window, cx| {
                cx.emit(ItemsDropped::new(paths.to_vec(), destination.clone(), window));
            })))
            .child(
                item_list("parent_files", self.items.clone())
                    .current(self.current)
                    .selection(selection)
                    .clipboard(cx.state().clipboard.read(cx).clone())
                    .track_scroll(&self.scroll_handle)
                    .on_item_clicked(
                        move |evt, _, cx| {
                            if evt.item.is_dir() {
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
