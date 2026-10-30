use gpui::{Entity, FontWeight, Render, Subscription, UniformListScrollHandle, Window, div, prelude::*, px};
use crate::colors;
use crate::components::current_folder::{CurrentFolder, SelectedItemChanged};
use crate::components::spinner;
use crate::components::item_list::{item_list, set_scroll_offset};
use quickfiles_core::files::QuickItem;
use crate::features::files::sort_items;
use crate::structs::{FolderContent, FolderPanel, ShownFolder, ShownFolderEvent, StateExtension, TabData, TabEvent};

/// Preview of the selected item: the children of a folder, or an empty
/// panel for files.
pub struct Preview {
    folder: ShownFolder,
    // Sorted copy of the folder's items, rebuilt when it or the order changes
    items: Entity<Vec<QuickItem>>,
    scroll_handle: UniformListScrollHandle,
    tab: Entity<TabData>,
    tab_sub: Subscription,
}

impl Preview {
    pub fn new(tab: Entity<TabData>, cur_folder: &Entity<CurrentFolder>, cx: &mut Context<Self>) -> Self {
        cx.subscribe(cur_folder, |this: &mut Preview, _, evt: &SelectedItemChanged, cx| {
            this.show(evt.0.clone(), cx);
        }).detach();
        let clipboard = cx.state().clipboard.clone();
        cx.observe(&clipboard, |_, _, cx| cx.notify()).detach();
        let show_hidden = cx.state().show_hidden.clone();
        cx.observe(&show_hidden, |this, _, cx| this.rebuild_items(cx)).detach();

        let mut view = Self {
            folder: ShownFolder::default(),
            items: cx.new(|_| vec![]),
            scroll_handle: UniformListScrollHandle::new(),
            tab_sub: cx.subscribe(&tab, Self::on_tab_event),
            tab,
        };
        // The current folder may have selected its item already: show it now
        let selected = cur_folder.read(cx).selected_item(cx);
        view.show(selected, cx);
        view
    }

    pub fn set_tab(&mut self, tab: Entity<TabData>, cx: &mut Context<Self>) {
        self.tab = tab;
        self.tab_sub = cx.subscribe(&self.tab, Self::on_tab_event);
        self.rebuild_items(cx);
    }

    fn on_tab_event(&mut self, _: Entity<TabData>, evt: &TabEvent, cx: &mut Context<Self>) {
        if *evt == TabEvent::SortChanged {
            self.rebuild_items(cx);
        }
    }

    /// Shows the content of `item` if it is a folder; files have no preview yet.
    pub fn show(&mut self, item: Option<QuickItem>, cx: &mut Context<Self>) {
        let folder = item.filter(QuickItem::is_dir).map(|item| item.path);
        ShownFolder::show(self, folder, cx);
    }

    fn rebuild_items(&mut self, cx: &mut Context<Self>) {
        let mut sorted = self.folder.folder()
            .map(|folder| folder.read(cx).items().to_vec())
            .unwrap_or_default();
        if !*cx.state().show_hidden.read(cx) {
            sorted.retain(|item| !item.hidden);
        }
        sort_items(&mut sorted, &self.tab.read(cx).sort());
        self.items.update(cx, |items, _| *items = sorted);
        cx.notify();
    }
}

impl FolderPanel for Preview {
    fn shown_folder(&mut self) -> &mut ShownFolder {
        &mut self.folder
    }

    fn on_shown_folder_event(&mut self, event: ShownFolderEvent, cx: &mut Context<Self>) {
        if let ShownFolderEvent::Replaced = event {
            set_scroll_offset(&self.scroll_handle, px(0.0));
        }
        self.rebuild_items(cx);
    }
}

impl Render for Preview {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let panel = div()
            .flex()
            .flex_col()
            .flex_grow_1()
            .flex_basis(px(0.0));

        match self.folder.folder() {
            None => panel,
            Some(folder) => {
                let folder = folder.read(cx);
                if let Some(error) = folder.error() {
                    return panel.child(
                        div()
                            .bg(colors::BACKGROUND_MARK)
                            .child(error.to_string())
                    );
                }
                let is_loading = matches!(folder.content(), FolderContent::Loading);
                // Hidden items leave a loaded folder empty too
                let is_empty = matches!(folder.content(), FolderContent::Loaded(_)) && self.items.read(cx).is_empty();
                let selection = self.tab.read(cx).selection().clone();

                panel.when(is_loading, |el| el.child(spinner("preview_loading")))
                .when(is_empty, |el| el.child(
                    div().font_weight(FontWeight::BOLD).child("Empty")
                ))
                .child(
                    item_list("preview_files", self.items.clone())
                        .selection(selection)
                        .clipboard(cx.state().clipboard.read(cx).clone())
                        .track_scroll(&self.scroll_handle)
                )
            }
        }
    }
}
