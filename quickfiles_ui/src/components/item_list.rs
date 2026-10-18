use std::sync::Arc;

use gpui::{App, ElementId, Entity, IntoElement, Pixels, RenderOnce, UniformListScrollHandle, Window, point, px, uniform_list, prelude::*};

use crate::{components::item::item, structs::QuickItem};

#[derive(Clone, Debug)]
pub struct ItemClickedEvent {
    pub item: QuickItem,
    pub index: usize
}

type ItemClickedEvHandler = Arc<dyn Fn(ItemClickedEvent, &mut Window, &mut App) + 'static>;

#[derive(IntoElement)]
pub struct ItemList {
    id: ElementId,
    items: Entity<Vec<QuickItem>>,
    current: Option<usize>,
    scroll_handle: Option<UniformListScrollHandle>,
    on_item_clicked: Option<ItemClickedEvHandler>
}

impl ItemList {
    pub fn current(mut self, idx: Option<usize>) -> Self {
        self.current = idx;
        self
    }

    pub fn track_scroll(mut self, handle: &UniformListScrollHandle) -> Self {
        self.scroll_handle = Some(handle.clone());
        self
    }

    pub fn on_item_clicked(mut self, handler: impl Fn(ItemClickedEvent, &mut Window, &mut App) + 'static) -> Self {
        self.on_item_clicked = Some(Arc::new(handler));
        self
    }
}


impl RenderOnce for ItemList {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let items = self.items.read(cx).clone();
        let item_count = items.len();
        let items = Arc::new(items);
        let current = self.current;
        let on_click = self.on_item_clicked;
        let scroll_handle = self.scroll_handle;

        uniform_list(
            self.id,
            item_count,
            move |range, _win, _cx| {
                range.map(|idx| {
                    let entry = items[idx].clone();
                    let action = on_click.clone();
                    let item_clone = entry.clone();

                    item(idx, entry)
                        .when(Some(idx) == current, |i| i.is_current())
                        .on_mouse_down(
                            gpui::MouseButton::Left,
                            move |_, win, app| {
                                if let Some(handler) = &action {
                                    handler(
                                        ItemClickedEvent { item: item_clone.clone(), index: idx },
                                        win,
                                        app,
                                    );
                                }
                            },
                        )
                }).collect()
            },
        )
        .when_some(scroll_handle, |list, handle| list.track_scroll(&handle))
        .flex_basis(gpui::px(0.0))
        .flex_grow(1.0)
    }
}

/// Sets the vertical scroll offset of a list tracked by `handle`.
pub fn set_scroll_offset(handle: &UniformListScrollHandle, y: Pixels) {
    handle.0.borrow().base_handle.set_offset(point(px(0.0), y));
}

pub fn item_list(id: impl Into<ElementId>, items: Entity<Vec<QuickItem>>) -> ItemList {
    ItemList {
        id: id.into(),
        items,
        current: None,
        scroll_handle: None,
        on_item_clicked: None,
    }
}
