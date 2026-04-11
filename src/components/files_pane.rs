use std::{fs::{self, DirEntry}, path::PathBuf};
use anyhow::Result;
use gpui::{prelude::*, px, Context, Entity, Styled, StatefulInteractiveElement, FocusHandle, Focusable, ParentElement, Render, div};
use crate::{components::{Item}, structs::{QuickItem, TabData}};

pub struct FilesPane {
    pub tab_data: Entity<TabData>,
    pub focus_handle: FocusHandle,
    pub path: Option<PathBuf>,
    pub items: Vec<QuickItem>
}

impl FilesPane {
    pub fn new(tab_data: Entity<TabData>, path: Option<PathBuf>, cx: &mut Context<Self>) -> Self {
        Self {
            tab_data,
            path,
            items: vec![],
            focus_handle: cx.focus_handle(),
        }
    }
    
    pub fn load_folder(&mut self) -> Result<()> {
        if self.path.is_none() {
            self.items = vec![];
            return Ok(())
        }
        
        let items = fs::read_dir(self.path.as_ref().unwrap().clone())?;
        let mut entries = items
            .map(|it| it.unwrap().into())
            .collect::<Vec<QuickItem>>();
            
        entries.sort();
        
        self.items = entries;
        
        Ok(())
    }
}

impl Focusable for FilesPane {
    fn focus_handle(&self, cx: &gpui::App) -> FocusHandle {
        self.focus_handle.clone()
    }
}

impl Render for FilesPane {
    fn render(&mut self, window: &mut gpui::Window, cx: &mut gpui::Context<Self>) -> impl gpui::IntoElement {
        div()
            .id("element-list")
            .flex()
            .flex_col()
            .flex_grow()
            .flex_basis(px(0.0))
            .overflow_y_scroll()
            .track_focus(&self.focus_handle(cx))
            .children(
                self.items.iter().map(
                    |item: &QuickItem| cx.new(|cx| Item::new(item.clone(), cx))
                ).collect::<Vec<Entity<Item>>>()
            )
    }
}
