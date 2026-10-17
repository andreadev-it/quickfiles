use std::sync::Arc;
use std::path::PathBuf;
use gpui::{App, Entity, FocusHandle, Focusable, FontWeight, Render, Subscription, Window, div, prelude::*, px};
use crate::colors;
use crate::components::item_list::{ItemClickedEvent, item_list};
use crate::structs::{AppState, QuickItem};
use crate::features::files::load_dir;
use crate::features::tabs::TabExtension;

pub struct CurrentFolder {
    items: Entity<Vec<QuickItem>>,
    current: Entity<usize>,
    error: Option<String>,
    tab_sub: Option<Subscription>,
    pub focus_handle: FocusHandle
}

impl CurrentFolder {
    pub fn new(cx: &mut App) -> Self {
        Self { 
            items: cx.new(|_| vec![]),
            current: cx.new(|_| 0),
            error: None,
            tab_sub: None,
            focus_handle: cx.focus_handle()
        }
    }

    // Follows the current tab: loads its path and observes it for path changes.
    // Replacing the subscription drops the observer on the previous tab.
    fn watch_cur_tab(&mut self, cx: &mut Context<Self>) {
        let tab = cx.get_cur_tab();
        self.on_path_changed(tab.read(cx).path(), cx);
        self.tab_sub = Some(cx.observe(&tab, |this: &mut CurrentFolder, tab, cx| {
            let path_opt = tab.read(cx).path();
            this.on_path_changed(path_opt, cx);
        }));
    }

    pub fn on_path_changed(&mut self, path_opt: Option<PathBuf>, cx: &mut Context<Self>) {
        match path_opt {
            None => {
                self.error = None;
                self.items = cx.new(|_| vec![]);
            },
            Some(path) => {
                let items = match load_dir(&path) {
                    Ok(items) => {
                        self.error = None;
                        items
                    },
                    Err(e) => {
                        self.error = Some(e.to_string());
                        vec![]
                    }
                };
                self.items = cx.new(|_| items);
            }
        };
        cx.notify();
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
        view.watch_cur_tab(cx);

        // check for changes in tab
        let cur_tab_id = cx.global::<AppState>().curtab.clone();
        cx.observe(&cur_tab_id, |this: &mut CurrentFolder, _, cx| {
            this.watch_cur_tab(cx);
        }).detach();

        view
    })
}
