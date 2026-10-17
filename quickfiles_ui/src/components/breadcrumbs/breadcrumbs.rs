use std::{path::{Path, PathBuf}, sync::Arc};
use gpui::{App, Div, Element, ElementId, InteractiveElement, IntoElement, MouseButton, ParentElement, RenderOnce, SharedString, Stateful, StatefulInteractiveElement, StyleRefinement, Styled, Window, div, px};
use itertools::Itertools;
use crate::{colors, components::breadcrumbs::crumb::crumb};

#[derive(Clone, Debug)]
pub struct CrumbClickedEvent {
    pub path: PathBuf
}

type CrumbClickedEvHandler = Arc<dyn Fn(CrumbClickedEvent, &mut Window, &mut App) + 'static>;

#[derive(IntoElement)]
pub struct Breadcrumbs {
    div: Stateful<Div>,
    crumbs: Vec<(PathBuf, SharedString, bool)>,
    on_crumb_clicked: Option<CrumbClickedEvHandler>
}

impl InteractiveElement for Breadcrumbs {
    fn interactivity(&mut self) -> &mut gpui::Interactivity {
        self.div.interactivity()
    }
}

impl Styled for Breadcrumbs {
    fn style(&mut self) -> &mut StyleRefinement {
        self.div.style()
    }
}

impl Breadcrumbs {
    pub fn on_crumb_clicked(mut self, handler: impl Fn(CrumbClickedEvent, &mut Window, &mut App) + 'static) -> Self {
        self.on_crumb_clicked = Some(Arc::new(handler));
        self
    }
    
    pub fn update_tab_path(path: PathBuf) {
        println!("Setting path to: {:?}", path);
    }
    
}

impl RenderOnce for Breadcrumbs {
    // fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        let seps: Vec<Div> = (1..self.crumbs.len()).map(|_| div().child("/".to_string())).collect();
        self.div
            .flex()
            .flex_row()
            .p_1()
            .bg(colors::BACKGROUND_ALT)
            .child(
                div()
                    .id("breadcrumbs_inner")
                    .flex()
                    .flex_row()
                    .flex_grow(1.0)
                    .flex_basis(px(0.0))
                    .items_center()
                    .gap_1()
                    .overflow_x_scroll()
                    .children(
                        self.crumbs
                            .iter()
                            .map(|(crumb_path, crumb_label, active)| {
                                let path = crumb_path.clone();
                                let path_clone = path.clone();
                                let action = self.on_crumb_clicked.clone();
                                
                                div().child(
                                    crumb("crumb", crumb_label)
                                        .active(*active)
                                        .on_mouse_down(
                                            MouseButton::Left,
                                            move |_, win, app| {
                                                if let Some(handler) = &action {
                                                    let evt = CrumbClickedEvent {
                                                        path: path_clone.clone()
                                                    };
                                                    handler(evt, win, app);
                                                }
                                            }
                                        )
                                        .into_element()
                                )
                            })
                            .interleave(seps.into_iter())
                    )
            )
    }
}

pub fn breadcrumbs(id: impl Into<ElementId>, path: &Path) -> Breadcrumbs {
    let crumbs = path_to_crumbs(&path);
    
    Breadcrumbs { 
        crumbs,
        on_crumb_clicked: None,
        div: div().id(id),
    }
}

fn path_to_crumbs(path: &Path) -> Vec<(PathBuf, SharedString, bool)> {
    let mut crumbs: Vec<(PathBuf, SharedString, bool)> = vec![];
    
    let mut path = if !path.is_dir() {
        let Some(parent) = path.parent() else {
            return vec![];
        };
        
        parent.to_owned()
    } else { 
        path.to_path_buf()
    };
    
    crumbs.push(crumb_data_from_path(&path, true));
    
    while let Some(parent) = path.parent() {
        crumbs.push(crumb_data_from_path(parent, false));
        path = parent.to_owned();
    }
    
    crumbs.reverse();
    
    crumbs
}

fn crumb_data_from_path(path: &Path, active: bool) -> (PathBuf, SharedString, bool) {
    let label = if path.parent().is_none() {
        "root".to_string()
    } else {
        path.file_name()
            .map(|str| str.to_string_lossy().to_string())
            .unwrap_or("unknown".to_string())
    };
    
    (
        path.to_owned(),
        label.into(),
        active
    )
}
