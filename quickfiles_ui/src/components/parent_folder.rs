use std::path::PathBuf;
use gpui::{App, Entity, Render, ScrollStrategy, Subscription, UniformListScrollHandle, Window, div, prelude::*, px};
use crate::components::item_list::{item_list, set_scroll_offset};
use crate::structs::{AppState, QuickItem, TabData, TabEvent};
use crate::features::files::load_dir;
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
            if *evt == TabEvent::PathChanged {
                let path_opt = tab.read(cx).path();
                this.on_path_changed(path_opt, cx);
            }
        }));
    }

    pub fn on_path_changed(&mut self, path_opt: Option<PathBuf>, cx: &mut Context<Self>) {
        let parent = path_opt.as_ref().and_then(|path| path.parent()).map(|p| p.to_path_buf());
        // Errors are not shown here: the parent is just a preview
        // and the current folder already reports them.
        let items = parent.as_ref()
            .and_then(|parent| load_dir(parent).ok())
            .unwrap_or_default();
        let cur_name = path_opt.as_ref()
            .and_then(|path| path.file_name())
            .map(|name| name.to_string_lossy().to_string());
        self.current = cur_name.and_then(|name| items.iter().position(|item| item.file_name == name));
        self.items = cx.new(|_| items);

        // The path cache entry of the parent folder may be saved by CurrentFolder while
        // handling this same event, so it is read once every subscriber is done.
        let view = cx.entity().downgrade();
        cx.defer(move |cx| {
            let _ = view.update(cx, |this, cx| this.restore_scroll(parent, cx));
        });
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
    fn render(&mut self, _: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .flex()
            .flex_col()
            .flex_basis(px(150.0))
            .child(
                item_list("parent_files", self.items.clone())
                    .current(self.current)
                    .track_scroll(&self.scroll_handle)
                    .on_item_clicked(
                        |evt, _, cx| {
                            if evt.item.is_dir() {
                                let tab = cx.get_cur_tab();
                                tab.update(cx, |tab, cx| {
                                    // I'm unwrapping because if an item in the current folder has been clicked,
                                    // it means that the current tab path must exist.
                                    let mut path = tab.path.clone().unwrap().parent().unwrap().to_owned();
                                    path.push(evt.item.file_name);
                                    tab.navigate_to(Some(path), cx);
                                })
                            }
                        })
            )
    }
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
