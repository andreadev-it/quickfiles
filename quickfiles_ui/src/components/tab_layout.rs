use gpui::{App, Entity, FocusHandle, Focusable, ParentElement, Render, Styled, Window, div, prelude::*};
use crate::features::transfer::{ItemsDropped, transfer_into};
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
        cx.subscribe(&cur_folder_view, Self::on_items_dropped).detach();
        cx.subscribe(&preview_view, Self::on_items_dropped).detach();
        cx.subscribe(&parent_folder_view, Self::on_items_dropped).detach();
        TabLayout { cur_folder_view, parent_folder_view, preview_view }
    }

    /// Puts the items in their destination, then reads the folders of all the
    /// panels again: the items may have left one of them and entered another.
    fn on_items_dropped<V>(&mut self, _: Entity<V>, evt: &ItemsDropped, cx: &mut Context<Self>) {
        let (paths, destination, operation) = (evt.paths.clone(), evt.destination.clone(), evt.operation);
        cx.spawn(async move |this, cx| {
            transfer_into(destination, paths, operation, cx).await;
            let _ = this.update(cx, |this, cx| {
                reload_panel(&this.cur_folder_view, cx);
                reload_panel(&this.parent_folder_view, cx);
                reload_panel(&this.preview_view, cx);
            });
        }).detach();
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
