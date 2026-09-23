use std::path::{Component, Path, PathBuf};
use gpui::{prelude::*, App, Entity, InteractiveElement, MouseButton, ParentElement, Render, Styled, div, px};

use crate::{colors, structs::TabData};

pub struct TabPath {
    tab_data: Option<Entity<TabData>>
}

impl TabPath {
    pub fn new(tab_data: Option<Entity<TabData>>) -> Self {
        Self { tab_data }
    }
    
    fn on_crumb_clicked(&self, new_path: PathBuf, cx: &mut App) {
        if self.tab_data.is_none() {
            return;
        }
        
        self.tab_data.clone().unwrap().update(cx, |tab, cx| {
            tab.change_path(new_path);
            cx.notify();
        });
    }
}

impl Render for TabPath {
    fn render(&mut self, window: &mut gpui::Window, cx: &mut gpui::Context<Self>) -> impl gpui::IntoElement {
        if self.tab_data.is_none() {
            return div().child("No tab open");
        }
        
        let path = self.tab_data.clone().unwrap().read(cx).path();
        div()
            .flex()
            .flex_row()
            .gap_1()
            .p_1()
            .bg(colors::BACKGROUND_ALT)
            .when_some(path, |curdiv, path| {
                curdiv.children(
                    path.components()
                        .map(|val| {
                            let mut cur_path = PathBuf::new();
                            for comp in path.components().take_while(|el| el != &val) {
                                cur_path.push(comp);
                            }
                            cur_path.push(val);
                            
                            div()
                                .px_1()
                                .bg(colors::BACKGROUND)
                                .rounded_md()
                                .on_mouse_down(
                                    MouseButton::Left,
                                    cx.listener(
                                        move |el, event, win, cx| Self::on_crumb_clicked(el, cur_path.clone(), cx)
                                    )
                                )
                                .child(val.as_os_str().to_string_lossy().to_string())
                            }
                        )
                )

            })
    }
}
