use std::sync::Arc;

use gpui::{App, Div, ElementId, Entity, IntoElement, RenderOnce, Stateful, StyleRefinement, Styled, Window, div, prelude::*, px};

use crate::{components::item::item, structs::QuickItem};

#[derive(Clone, Debug)]
pub struct ItemClickedEvent {
    pub item: QuickItem,
    pub index: usize
}

type ItemClickedEvHandler = Arc<dyn Fn(ItemClickedEvent, &mut Window, &mut App) + 'static>;

#[derive(IntoElement)]
pub struct ItemList {
    items: Entity<Vec<QuickItem>>,
    current: usize,
    div: Stateful<Div>,
    on_item_clicked: Option<ItemClickedEvHandler>
}

impl ItemList {
    pub fn current(mut self, idx: usize) -> Self {
        self.current = idx;
        self
    }

    pub fn on_item_clicked(mut self, handler: impl Fn(ItemClickedEvent, &mut Window, &mut App) + 'static) -> Self {
        self.on_item_clicked = Some(Arc::new(handler));
        self
    }
}

impl Styled for ItemList {
    fn style(&mut self) -> &mut StyleRefinement {
        self.div.style()
    }
}

impl RenderOnce for ItemList {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        self.div
            .flex_basis(px(0.0))
            .flex_col()
            .flex_grow()
            .overflow_y_scroll()
            .children(
                self.items
                    .read(cx)
                    .iter()
                    .enumerate()
                    .map(|(idx, i)| {
                        let action = self.on_item_clicked.clone();
                        let item_clone = i.clone();
                        
                        item("item", i.clone())
                            .when(idx == self.current, |i| i.is_current())
                            .on_mouse_down(
                                gpui::MouseButton::Left,
                                move |_, win, app| {
                                    if let Some(handler) = &action {
                                        let evt = ItemClickedEvent {
                                            item: item_clone.clone(),
                                            index: idx
                                        };
                                        handler(evt, win, app);
                                    }
                                }
                            )
                    })
            )
    }
}

pub fn item_list(id: impl Into<ElementId>, items: Entity<Vec<QuickItem>>) -> ItemList {
    ItemList {
        items,
        current: 0,
        div: div().id(id),
        on_item_clicked: None
    }
}



// use std::{fs::{self, DirEntry}, path::PathBuf};
// use anyhow::Result;
// use gpui::{prelude::*, px, Context, Entity, Styled, StatefulInteractiveElement, FocusHandle, Focusable, ParentElement, Render, div};
// use crate::{components::{Item}, structs::{QuickItem, TabData}};

// pub struct FilesPane {
//     pub tab_data: Entity<TabData>,
//     pub focus_handle: FocusHandle,
//     pub path: Option<PathBuf>,
//     pub items: Vec<QuickItem>
// }

// impl FilesPane {
//     pub fn new(tab_data: Entity<TabData>, path: Option<PathBuf>, cx: &mut Context<Self>) -> Self {
//         Self {
//             tab_data,
//             path,
//             items: vec![],
//             focus_handle: cx.focus_handle(),
//         }
//     }
    
//     pub fn load_folder(&mut self) -> Result<()> {
//         if self.path.is_none() {
//             self.items = vec![];
//             return Ok(())
//         }
        
//         let items = fs::read_dir(self.path.as_ref().unwrap().clone())?;
//         let mut entries = items
//             .map(|it| it.unwrap().into())
//             .collect::<Vec<QuickItem>>();
            
//         entries.sort();
        
//         self.items = entries;
        
//         Ok(())
//     }
// }

// impl Focusable for FilesPane {
//     fn focus_handle(&self, cx: &gpui::App) -> FocusHandle {
//         self.focus_handle.clone()
//     }
// }

// impl Render for FilesPane {
//     fn render(&mut self, window: &mut gpui::Window, cx: &mut gpui::Context<Self>) -> impl gpui::IntoElement {
//         div()
//             .id("element-list")
//             .flex()
//             .flex_col()
//             .flex_grow()
//             .flex_basis(px(0.0))
//             .overflow_y_scroll()
//             .track_focus(&self.focus_handle(cx))
//             .children(
//                 self.items.iter().map(
//                     |item: &QuickItem| cx.new(|cx| Item::new(item.clone(), cx))
//                 ).collect::<Vec<Entity<Item>>>()
//             )
//     }
// }
