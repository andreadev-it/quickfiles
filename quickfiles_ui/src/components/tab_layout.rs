use gpui::{App, Entity, EventEmitter, FocusHandle, Focusable, ParentElement, Render, Styled, Window, div, prelude::*};
use crate::features::transfer::ItemsDropped;
use crate::structs::{FolderPanel, reload_folder};

use crate::components::current_folder::CurrentFolder;
use crate::components::preview::Preview;
use crate::components::parent_folder::ParentFolder;
use crate::{components::breadcrumbs::breadcrumbs, structs::StateExtension};
use crate::features::tabs::TabExtension;

pub struct TabLayout {
    cur_folder_view: Entity<CurrentFolder>,
    parent_folder_view: Entity<ParentFolder>,
    preview_view: Entity<Preview>,
}

impl EventEmitter<ItemsDropped> for TabLayout {}

impl TabLayout {
    /// Shows the current tab, following it when it changes: the panels show
    /// the tab they are given and don't look for the current one themselves.
    pub fn new(cx: &mut Context<Self>) -> Self {
        let cur_tab_id = cx.state().curtab.clone();
        cx.observe(&cur_tab_id, |this: &mut TabLayout, _, cx| this.show_cur_tab(cx)).detach();

        let devices = cx.state().devices.clone();
        cx.observe(&devices, |_, _, cx| cx.notify()).detach();

        let tab = cx.get_cur_tab();
        let cur_folder_view = cx.new(|cx| CurrentFolder::new(tab.clone(), cx));
        let preview_view = cx.new(|cx| Preview::new(tab.clone(), &cur_folder_view, cx));
        let parent_folder_view = cx.new(|cx| ParentFolder::new(tab, cx));
        cx.subscribe(&cur_folder_view, Self::forward_drop).detach();
        cx.subscribe(&preview_view, Self::forward_drop).detach();
        cx.subscribe(&parent_folder_view, Self::forward_drop).detach();
        TabLayout { cur_folder_view, parent_folder_view, preview_view }
    }

    fn forward_drop<V>(&mut self, _: Entity<V>, evt: &ItemsDropped, cx: &mut Context<Self>) {
        cx.emit(evt.clone());
    }

    /// Reads the folders of all the panels again.
    pub fn reload_panels(&self, cx: &mut App) {
        reload_panel(&self.cur_folder_view, cx);
        reload_panel(&self.parent_folder_view, cx);
        reload_panel(&self.preview_view, cx);
    }

    pub fn cur_folder_view(&self) -> &Entity<CurrentFolder> {
        &self.cur_folder_view
    }

    fn show_cur_tab(&mut self, cx: &mut Context<Self>) {
        let tab = cx.get_cur_tab();
        self.cur_folder_view.update(cx, |view, cx| view.set_tab(tab.clone(), cx));
        self.parent_folder_view.update(cx, |view, cx| view.set_tab(tab.clone(), cx));
        self.preview_view.update(cx, |view, cx| view.set_tab(tab, cx));
        cx.notify();
    }
}

fn reload_panel<P: FolderPanel>(panel: &Entity<P>, cx: &mut App) {
    panel.update(cx, |panel, cx| {
        if let Some(folder) = panel.shown_folder().folder() {
            reload_folder(folder, cx).detach();
        }
    });
}

impl Focusable for TabLayout {
    fn focus_handle(&self, cx: &App) -> FocusHandle {
        self.cur_folder_view.read(cx).focus_handle(cx)
    }
}

impl Render for TabLayout {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let state = cx.state();
        let path = state.cur_tab(cx).read(cx).path();
        let devices = state.devices.read(cx);
        
        div()
            .flex()
            .flex_col()
            .flex_grow(1.0)
            .child(breadcrumbs("crumbs", &path, devices)
                .on_crumb_clicked(|evt, _, app| {
                    app.change_cur_path(evt.path);
                })
            )
            .child(
                div()
                    .flex()
                    .flex_row()
                    .flex_grow(1.0)
                    .child(self.parent_folder_view.clone())
                    .child(self.cur_folder_view.clone())
                    .child(self.preview_view.clone())
            )
    }
}

#[cfg(test)]
mod tests {
    use std::cell::RefCell;
    use std::path::{Path, PathBuf};
    use std::rc::Rc;
    use gpui::{TestAppContext, px};
    use crate::components::current_folder::SelectedItemChanged;
    use crate::structs::{PathCacheEntry, TabData};
    use crate::test_support::{FakeFolder, init_app};
    use super::*;

    const FOLDERS: &[FakeFolder] = &[("/one", &["a", "b", "c"]), ("/two", &["d", "e"])];

    /// A tab opened on `path` with `selected` as the current item, not shown yet.
    fn new_tab(path: &str, selected: Option<&str>, cx: &mut TestAppContext) -> Entity<TabData> {
        let tab = cx.update(|cx| cx.update_state(|state, cx| state.add_tab(PathBuf::from(path), cx)));
        tab.update(cx, |tab, cx| tab.select(selected.map(String::from), cx));
        tab
    }

    fn activate(tab: &Entity<TabData>, cx: &mut TestAppContext) {
        cx.update(|cx| {
            let id = tab.read(cx).id();
            cx.set_cur_tab(&id);
        });
        cx.run_until_parked();
    }

    fn current_name(layout: &Entity<TabLayout>, cx: &mut TestAppContext) -> Option<String> {
        cx.update(|cx| {
            let item = layout.read(cx).cur_folder_view.read(cx).selected_item(cx);
            item.map(|item| item.file_name().into_owned())
        })
    }

    #[gpui::test]
    fn each_tab_keeps_its_current_item_in_the_same_folder(cx: &mut TestAppContext) {
        init_app(FOLDERS, cx);
        let first = cx.update(|cx| cx.get_cur_tab());
        let layout = cx.new(TabLayout::new);
        cx.run_until_parked();
        assert_eq!(current_name(&layout, cx).as_deref(), Some("a"));

        // The preview and the status bar follow this event
        let cur_folder = layout.read_with(cx, |layout, _| layout.cur_folder_view.clone());
        let told = Rc::new(RefCell::new(None));
        cx.update(|cx| {
            let told = told.clone();
            cx.subscribe(&cur_folder, move |_, SelectedItemChanged(item), _| {
                *told.borrow_mut() = item.as_ref().map(|item| item.file_name().into_owned());
            }).detach();
        });
        let second = new_tab("/one", Some("c"), cx);
        activate(&second, cx);
        assert_eq!(current_name(&layout, cx).as_deref(), Some("c"));
        assert_eq!(told.borrow().as_deref(), Some("c"));

        activate(&first, cx);
        assert_eq!(current_name(&layout, cx).as_deref(), Some("a"));
        assert_eq!(second.read_with(cx, |tab, _| tab.selected()).as_deref(), Some("c"));
    }

    #[gpui::test]
    fn a_tab_on_another_folder_shows_its_current_item(cx: &mut TestAppContext) {
        init_app(FOLDERS, cx);
        let layout = cx.new(TabLayout::new);
        cx.run_until_parked();
        let tab = new_tab("/two", Some("e"), cx);
        activate(&tab, cx);
        assert_eq!(current_name(&layout, cx).as_deref(), Some("e"));
    }

    #[gpui::test]
    fn each_tab_keeps_its_order_and_scroll_in_the_same_folder(cx: &mut TestAppContext) {
        init_app(FOLDERS, cx);
        let first = cx.update(|cx| cx.get_cur_tab());
        let layout = cx.new(TabLayout::new);
        cx.run_until_parked();
        let tab = new_tab("/one", None, cx);
        tab.update(cx, |tab, cx| {
            tab.toggle_sort_reverse(cx);
            tab.update_path_cache(PathBuf::from("/one"), PathCacheEntry { selected: None, scroll_offset: px(-10.0) });
        });
        activate(&tab, cx);
        // Without a current item of its own, the tab gets the first in its order
        assert_eq!(current_name(&layout, cx).as_deref(), Some("c"));

        // Leaving the tab saves the scroll the panel had
        activate(&first, cx);
        let scroll = tab.read_with(cx, |tab, _| tab.path_cache_entry(Path::new("/one")).map(|entry| entry.scroll_offset));
        assert_eq!(scroll, Some(px(-10.0)));
    }
}
