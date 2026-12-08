use std::{path::{Path, PathBuf}, sync::Arc};
use gpui::{App, Div, prelude::FluentBuilder, ElementId, InteractiveElement, IntoElement, MouseButton, ParentElement, RenderOnce, SharedString, Stateful, StatefulInteractiveElement, StyleRefinement, Styled, Window, div, px};
use itertools::Itertools;
use quickfiles_core::devices::{Device, DeviceKind};
use crate::{components::{EventHandler, crumb::crumb}, structs::ThemeExtension};
use crate::features::devices::{device_containing, device_icon};

#[derive(Clone, Debug)]
pub struct CrumbClickedEvent {
    pub path: PathBuf
}

/// One step of the path the breadcrumbs show.
struct CrumbEntry {
    path: PathBuf,
    label: SharedString,
    icon: Option<&'static str>,
    active: bool,
}

#[derive(IntoElement)]
pub struct Breadcrumbs {
    div: Stateful<Div>,
    crumbs: Vec<CrumbEntry>,
    on_crumb_clicked: Option<EventHandler<CrumbClickedEvent>>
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
}

impl RenderOnce for Breadcrumbs {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = *cx.theme();
        let seps: Vec<Div> = (1..self.crumbs.len()).map(|_| div().child("/".to_string())).collect();
        self.div
            .flex()
            .flex_row()
            .p_1()
            .bg(theme.panel_background)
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
                            .enumerate()
                            .map(|(index, entry)| {
                                let path_clone = entry.path.clone();
                                let action = self.on_crumb_clicked.clone();
                                
                                div().child(
                                    crumb(("crumb", index), entry.label.clone())
                                        .active(entry.active)
                                        .when_some(entry.icon, |crumb, name| crumb.icon(name))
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
                            .interleave(seps)
                    )
            )
    }
}

/// Starts from the device holding `path`, or from the computer's root while
/// no device holds it, as before the daemon lists them.
pub fn breadcrumbs(id: impl Into<ElementId>, path: &Path, devices: &[Device]) -> Breadcrumbs {
    Breadcrumbs { 
        crumbs: path_to_crumbs(path, devices),
        on_crumb_clicked: None,
        div: div().id(id),
    }
}

fn path_to_crumbs(path: &Path, devices: &[Device]) -> Vec<CrumbEntry> {
    let device = device_containing(path, devices);
    let mut crumbs: Vec<CrumbEntry> = path.ancestors()
        .take_while(|ancestor| device.is_none_or(|device| device.mount_point.as_deref().is_some_and(|mount_point| ancestor.starts_with(mount_point))))
        .enumerate()
        .map(|(index, ancestor)| crumb_entry(ancestor, index == 0, device))
        .collect();

    crumbs.reverse();
    
    crumbs
}

fn crumb_entry(path: &Path, active: bool, device: Option<&Device>) -> CrumbEntry {
    let (label, icon) = match device {
        Some(device) if device.mount_point.as_deref() == Some(path) => (device.name.clone(), Some(device_icon(device.kind))),
        _ if path.parent().is_none() => ("root".to_string(), Some(device_icon(DeviceKind::Root))),
        _ => (
            path.file_name()
                .map(|str| str.to_string_lossy().to_string())
                .unwrap_or("unknown".to_string()),
            None
        ),
    };
    
    CrumbEntry {
        path: path.to_owned(),
        label: label.into(),
        icon,
        active,
    }
}
