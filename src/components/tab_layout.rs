use std::ops::Deref;

use crate::{
    colors,
    components::{FilesPane, tab_path::TabPath},
    structs::{AppState, TabData}
};
use gpui::{div, prelude::*, px, App, Entity, FocusHandle, Focusable, ParentElement, StatefulInteractiveElement, Styled};

pub struct TabLayout {
    pub tab_data: Option<Entity<TabData>>,
    pub tab_path: Entity<TabPath>,
    // pub files_pane: Entity<FilesPane>,
    // pub parent_pane: Entity<FilesPane>,
    pub focus_handle: FocusHandle
}

impl TabLayout {
    pub fn new(cx: &mut Context<Self>) -> Self {
        let (tab, tab_idx) = {
            let state = cx.global::<AppState>();
            (state.cur_tab(cx), state.curtab.clone())
        };
        let tab_clone = tab.clone();
        
        cx.observe(&tab_idx, |layout, curtab, cx| {
            let app_state = cx.global::<AppState>();
            layout.tab_data = app_state.cur_tab(cx);
        }).detach();
        
        Self {
            tab_data: tab,
            tab_path: cx.new(|_| TabPath::new(tab_clone)),
            focus_handle: cx.focus_handle()
        }
        
        // let path = tab.read(cx).path.clone();
        // let parent_opt = path.parent().map(|p| p.to_path_buf());
        
        // // main files pane
        // let tab_clone = tab.clone();
        // let files_pane = cx.new(|cx| FilesPane::new(tab_clone, Some(path), cx));
        
        // files_pane.update(cx, |pane, _| {
        //     let _ = pane.load_folder();
        // });
        
        // // parent folder pane
        // let tab_clone = tab.clone();
        // let parent_pane = cx.new(
        //     |cx| FilesPane::new(tab_clone, parent_opt, cx)
        // );
        
        // parent_pane.update(cx, |parent, _| {
        //     let _ = parent.load_folder();
        // });
        
        // let tab_clone = tab.clone();
        // cx.observe(&tab, move |tab_layout, tab_data, cx| {
        //     println!("Path changed");
            
        //     let path = tab_clone.read(cx).path.clone();
        //     let path_clone = path.clone();
        //     let parent_opt = path_clone.parent().map(|p| p.to_path_buf());
            
        //     tab_layout.files_pane.update(cx,|pane, cx| {
        //         pane.path = Some(path);
        //         pane.load_folder();
        //         cx.notify();
        //     });
            
        //     tab_layout.parent_pane.update(cx, move |pane, cx| {
        //         pane.path = parent_opt;
        //         pane.load_folder();
        //         cx.notify();
        //     });
            
        //     cx.notify();
        // }).detach();

        // let tab_clone = tab.clone();
        // Self {
        //     tab_data: tab.clone(),
        //     tab_path: cx.new(|_| TabPath::new(tab_clone)),
        //     files_pane,
        //     parent_pane,
        //     focus_handle: cx.focus_handle(),
        // }
    }
}

impl Focusable for TabLayout {
    fn focus_handle(&self, _: &App) -> gpui::FocusHandle {
        self.focus_handle.clone()
    }
}

impl Render for TabLayout {
    fn render(&mut self, window: &mut gpui::Window, cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .flex()
            .flex_col()
            .flex_grow()
            .child(
                self.tab_path.clone()
            )
            .child(
                div()
                    .id("panes")
                    .flex()
                    .flex_row()
                    .flex_basis(px(0.0))
                    .flex_grow()
                    .overflow_y_scroll()
                    // .child(self.parent_pane.clone())
                    // .child(self.files_pane.clone())
                    .child(div().flex_grow().flex_basis(px(0.0)).child("Preview"))
            )
            .child(
                div()
                    .bg(colors::BACKGROUND_ALT)
                    .child("Dati elementi qui")
            )
    }
}
