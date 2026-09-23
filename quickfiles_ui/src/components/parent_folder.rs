use std::{fs, path::PathBuf};
use gpui::{App, Entity, Render, Window, div, prelude::*, px};
use itertools::Itertools;
use crate::components::item_list::item_list;
use crate::structs::QuickItem;
use crate::features::tabs::TabExtension;

pub struct ParentFolder {
    items: Entity<Vec<QuickItem>>,
    // pub focus_handle: FocusHandle
}

impl ParentFolder {
    pub fn new(cx: &mut App) -> Self {
        Self { 
            items: cx.new(|_| vec![])
            // focus_handle: cx.focus_handle()
        }
    }

    pub fn on_path_changed(&mut self, path_opt: Option<PathBuf>, cx: &mut App) {
        match path_opt {
            None => self.items = cx.new(|_| vec![]),
            Some(path) => {
                let parent = path.parent();
                if parent.is_none() {
                    self.items = cx.new(|_| vec![]);
                    return;
                }
                let path = parent.unwrap();
                self.items = cx.new(
                    |_| fs::read_dir(path)
                        .unwrap()
                        .map(|item| item.unwrap().into())
                        .sorted_by(|a: &QuickItem, b: &QuickItem|  a.cmp(&b))
                        .collect::<Vec<QuickItem>>()
                )
            }   
        };
    }
}

// impl Focusable for CurrentFolder {
//     fn focus_handle(&self, _: &App) -> FocusHandle {
//         self.focus_handle.clone()
//     }
// }

impl Render for ParentFolder {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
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
                                    tab.path = Some(path);
                                    cx.notify()
                                })
                            }
                        })
            )
    }
}

pub fn parent_folder_view(cx: &mut App) -> Entity<ParentFolder> {
    cx.new(|cx| {
        let mut view = ParentFolder::new(cx);
        let curtab = cx.get_cur_tab();
        view.on_path_changed(curtab.read(cx).path.clone(), cx);
        cx.observe(&curtab, |this: &mut ParentFolder, tab, cx| {
            let path_opt = tab.read(cx).path();
            this.on_path_changed(path_opt, cx);
        }).detach();
        view
    })
}
