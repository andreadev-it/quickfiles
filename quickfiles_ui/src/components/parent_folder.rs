use std::path::PathBuf;
use gpui::{App, Entity, Render, Subscription, Window, div, prelude::*, px};
use crate::components::item_list::item_list;
use crate::structs::{AppState, QuickItem, TabEvent};
use crate::features::files::load_dir;
use crate::features::tabs::TabExtension;

pub struct ParentFolder {
    items: Entity<Vec<QuickItem>>,
    tab_sub: Option<Subscription>,
    // pub focus_handle: FocusHandle
}

impl ParentFolder {
    pub fn new(cx: &mut App) -> Self {
        Self { 
            items: cx.new(|_| vec![]),
            tab_sub: None,
            // focus_handle: cx.focus_handle()
        }
    }

    fn watch_cur_tab(&mut self, cx: &mut Context<Self>) {
        let tab = cx.get_cur_tab();
        self.on_path_changed(tab.read(cx).path(), cx);
        self.tab_sub = Some(cx.subscribe(&tab, |this: &mut ParentFolder, tab, evt, cx| {
            if *evt == TabEvent::PathChanged {
                let path_opt = tab.read(cx).path();
                this.on_path_changed(path_opt, cx);
            }
        }));
    }

    pub fn on_path_changed(&mut self, path_opt: Option<PathBuf>, cx: &mut Context<Self>) {
        match path_opt {
            None => self.items = cx.new(|_| vec![]),
            Some(path) => {
                // Errors are not shown here: the parent is just a preview
                // and the current folder already reports them.
                let items = path.parent()
                    .and_then(|parent| load_dir(parent).ok())
                    .unwrap_or_default();
                self.items = cx.new(|_| items);
            }
        };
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
