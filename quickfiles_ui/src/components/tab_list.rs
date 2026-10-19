use std::sync::Arc;
use gpui::{App, Div, ElementId, Entity, InteractiveElement, Interactivity, IntoElement, MouseButton, RenderOnce, Stateful, StyleRefinement, Styled, Window, div, prelude::*, px};
use uuid::Uuid;
use crate::{colors, structs::TabData};

#[derive(Clone, Debug)]
pub struct TabClickedEvent {
    pub id: Uuid
}

type TabClickedEvHandler = Arc<dyn Fn(TabClickedEvent, &mut Window, &mut App) + 'static>;

#[derive(IntoElement)]
pub struct TabList {
    div: Stateful<Div>,
    tabs: Vec<Entity<TabData>>,
    cur_tab_id: Uuid,
    on_tab_clicked: Option<TabClickedEvHandler>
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
    pub fn on_tab_clicked(mut self, handler: impl Fn(TabClickedEvent, &mut Window, &mut App) + 'static) -> Self {
        self.on_tab_clicked = Some(Arc::new(handler));
        self
    }
}

impl RenderOnce for TabList {
    fn render(self, _window: &mut Window, cx: &mut App) -> impl IntoElement {
        let tabs = self.tabs
            .iter()
            .map(|te| {
                let tab = te.read(cx);
                (tab.get_name(), tab.id)
            })
            .collect::<Vec<(String, Uuid)>>();
        
        self.div
            .flex()
            .flex_row()
            .gap(px(0.5))
            .items_center()
            .border_color(colors::BORDER_COLOR)
            .border_y_1()
            .when(tabs.len() > 1, |d| {
                d.children(
                    tabs.into_iter().map(|(tab_name, tab_id)| {
                        let is_curtab = tab_id.eq(&self.cur_tab_id);
                        let action = self.on_tab_clicked.clone();
    
                        div()
                            .border_color(colors::BORDER_COLOR)
                            .border_r_1()
                            .bg(colors::BACKGROUND)
                            .px_2()
                            .h_full()
                            .flex()
                            .items_center()
                            .when(
                                is_curtab,
                                |d| d.bg(colors::BACKGROUND_ALT)
                            )
                            .when(
                                !is_curtab,
                                |d| d.cursor_pointer()
                                    .hover(|d| d.bg(colors::BACKGROUND_ACTIVE))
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
            })
    }
}


pub fn tab_list(id: impl Into<ElementId>, cur_tab_id: Uuid, tabs: Vec<Entity<TabData>>) -> TabList {
    TabList {
        cur_tab_id,
        tabs,
        div: div().id(id),
        on_tab_clicked: None
    }
}
