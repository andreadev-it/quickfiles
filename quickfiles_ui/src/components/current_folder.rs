use std::io::{ErrorKind, Result as IoResult};
use std::sync::Arc;
use std::{fs, path::PathBuf};
use gpui::{App, Entity, FocusHandle, Focusable, FontWeight, Render, Window, div, prelude::*, px};
use itertools::Itertools;
use crate::colors;
use crate::components::item_list::{ItemClickedEvent, item_list};
use crate::structs::{AppState, QuickItem};
use crate::features::tabs::TabExtension;

pub struct CurrentFolder {
    items: Entity<Vec<QuickItem>>,
    current: Entity<usize>,
    error: Option<String>,
    pub focus_handle: FocusHandle
}

impl CurrentFolder {
    pub fn new(cx: &mut App) -> Self {
        Self { 
            items: cx.new(|_| vec![]),
            current: cx.new(|_| 0),
            error: None,
            focus_handle: cx.focus_handle()
        }
    }

    pub fn on_path_changed(&mut self, path_opt: Option<PathBuf>, cx: &mut App) {
        match path_opt {
            None => self.items = cx.new(|_| vec![]),
            Some(path) => {
                let dir = fs::read_dir(path);
                    
                let items = match dir {
                    IoResult::Ok(items) => {
                        self.error = None;
                        items
                            .map(|item| item.unwrap().into())
                            .sorted_by(|a: &QuickItem, b: &QuickItem|  a.cmp(&b))
                            .collect::<Vec<QuickItem>>()
                    },
                    IoResult::Err(e) => {
                        match e.kind() {
                            ErrorKind::PermissionDenied => self.error = Some("Permission denied".to_string()),
                            ErrorKind::NotFound => self.error = Some("Not found".to_string()),
                            _ => self.error = Some("Unknown error".to_string())
                        };
                        vec![]
                    }
                };
                self.items = cx.new(|_| items);
            }
        };
    }
}

impl Focusable for CurrentFolder {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus_handle.clone()
    }
}

impl Render for CurrentFolder {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let current = self.current.read(cx).clone();
        div()
            .flex()
            .flex_col()
            .flex_grow(1.0)
            .flex_basis(px(0.0))
            .when(
                self.error.is_none() && self.items.read(cx).len() == 0, 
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
                    .current(current)
                    .on_item_clicked(
                        |evt, _, cx| {
                            if evt.item.is_dir() {
                                let tab = cx.get_cur_tab();
                                tab.update(cx, |tab, cx| {
                                    // I'm unwrapping because if an item in the current folder has been clicked,
                                    // it means that the current tab path must exist.
                                    let mut path = tab.path.clone().unwrap();
                                    path.push(evt.item.file_name);
                                    tab.path = Some(path);
                                    cx.notify()
                                })
                            }
                        })
            )
    }
}

pub fn current_folder_view(cx: &mut App) -> Entity<CurrentFolder> {
    cx.new(|cx| {
        let mut view = CurrentFolder::new(cx);
        // load and check changes to path of specific tab
        // TODO: Non funziona. Forse devo creare un metodo "set_cur_tab" nel
        // componente che, oltre a lanciare "on_path_changed" aggiunga anche
        // l'observer e salvi la subscription come proprietà, che viene poi
        // eventulmente cancellata al cambio della tab.
        let curtab = cx.get_cur_tab();
        view.on_path_changed(curtab.read(cx).path.clone(), cx);
        cx.observe(&curtab, |this: &mut CurrentFolder, tab, cx| {
            let path_opt = tab.read(cx).path();
            this.on_path_changed(path_opt, cx);
        }).detach();

        // check for changes in tab
        let cur_tab_id = cx.global::<AppState>().curtab.clone();
        cx.observe(&cur_tab_id, |this: &mut CurrentFolder, id, cx| {
            let path_opt = cx.get_cur_tab().read(cx).path();
            this.on_path_changed(path_opt, cx);
        }).detach();
        
        view
    })
}
