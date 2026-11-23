use std::sync::Arc;
use gpui::{App, Div, ElementId, Entity, ExternalPaths, FileDragPaths, InteractiveElement, Interactivity, IntoElement, MouseButton, RenderOnce, Stateful, StyleRefinement, Styled, Window, div, prelude::*, px};
use uuid::Uuid;
use crate::{components::EventHandler, structs::{TabData, ThemeExtension}};

#[derive(Clone, Debug)]
pub struct TabClickedEvent {
    pub id: Uuid
}

#[derive(IntoElement)]
pub struct TabList {
    div: Stateful<Div>,
    tabs: Vec<Entity<TabData>>,
    cur_tab_id: Uuid,
    on_tab_clicked: Option<EventHandler<TabClickedEvent>>
}

impl Styled for TabList {
    fn style(&mut self) ->  &mut StyleRefinement {
        self.div.style()
    }
}

impl InteractiveElement for TabList {
    fn interactivity(&mut self) -> &mut Interactivity {
        self.div.interactivity()
    }
}

impl TabList {
    /// Also called when dragged items pass over the tab, so that they can be
    /// dropped in its folder.
    pub fn on_tab_clicked(mut self, handler: impl Fn(TabClickedEvent, &mut Window, &mut App) + 'static) -> Self {
        self.on_tab_clicked = Some(Arc::new(handler));
        self
    }
}

impl RenderOnce for TabList {
    fn render(self, _window: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = *cx.theme();
        let tabs = self.tabs
            .iter()
            .map(|te| {
                let tab = te.read(cx);
                (tab.get_name(), tab.id())
            })
            .collect::<Vec<(String, Uuid)>>();

        if tabs.len() == 1 {
            return self.div;
        }
        
        self.div
            .flex()
            .flex_row()
            .border_color(theme.border)
            .border_b_1()
            .child(
                div()
                    .id("tab_list_inner")
                    .flex()
                    .flex_row()
                    // A zero basis keeps the tabs from widening the layout below
                    .flex_grow(1.0)
                    .flex_basis(px(0.0))
                    .gap(px(0.5))
                    .items_center()
                    .overflow_x_scroll()
                    .children(
                        tabs.into_iter().map(|(tab_name, tab_id)| {
                            let is_curtab = tab_id.eq(&self.cur_tab_id);
                            let action = self.on_tab_clicked.clone();
                            let drag_action = self.on_tab_clicked.clone();

                            div()
                                .border_color(theme.border)
                                .border_r_1()
                                .bg(theme.background)
                                .px_2()
                                .py_1()
                                .h_full()
                                .flex_shrink_0()
                                .whitespace_nowrap()
                                .flex()
                                .items_center()
                                .when(
                                    is_curtab,
                                    |d| d.bg(theme.panel_background)
                                )
                                .when(
                                    !is_curtab,
                                    |d| d.map(|d| activate_on_drag_over::<FileDragPaths>(d, tab_id, drag_action.clone()))
                                        .map(|d| activate_on_drag_over::<ExternalPaths>(d, tab_id, drag_action))
                                        .cursor_pointer()
                                        .hover(|d| d.bg(theme.hover_background))
                                        .on_mouse_down(
                                            MouseButton::Left, 
                                            move |_, win, app| {
                                                if let Some(handler) = &action {
                                                    let evt = TabClickedEvent {
                                                        id: tab_id
                                                    };
                                                    handler(evt, win, app);
                                                }
                                            }
                                        )
                                )
                                .child(tab_name)
                        })
                    )
            )
    }
}


fn activate_on_drag_over<T: 'static>(tab: Div, id: Uuid, handler: Option<EventHandler<TabClickedEvent>>) -> Div {
    tab.on_drag_move::<T>(move |evt, win, app| {
        if let Some(handler) = &handler && evt.bounds.contains(&evt.event.position) {
            handler(TabClickedEvent { id }, win, app);
        }
    })
}

pub fn tab_list(id: impl Into<ElementId>, cur_tab_id: Uuid, tabs: Vec<Entity<TabData>>) -> TabList {
    TabList {
        cur_tab_id,
        tabs,
        div: div().id(id),
        on_tab_clicked: None
    }
}
