//! The sidebar: the markers, then the disks. It can take the focus, to go
//! through them with a cursor and open one, delete a marker or move it.

use gpui::{Action, App, Pixels, Point, SharedString, Context, Entity, EventEmitter, FocusHandle, Focusable, IntoElement, ParentElement, Render, ScrollHandle, Styled, Window, actions, div, prelude::*, px};

use quickfiles_core::config::Config;
use quickfiles_core::devices::Device;
use crate::components::{devices_section, markers_section, show_context_menu};
use crate::features::devices::{eject_device, navigate_to_device};
use crate::features::focus::FocusRight;
use crate::features::markers::{open_marker, show_icon_picker};
use crate::features::transfer::ItemsDropped;
use crate::input::{self, InputState, counted_actions};
use crate::structs::{MarkerId, Markers, StateExtension, ThemeExtension};

const KEY_CONTEXT: &str = "Sidebar";

actions!(sidebar, [
    GoToTop,
    GoToBottom,
    Open,
    DeleteMarker,
    /// Chooses the icon of the marker under the cursor
    ChangeMarkerIcon,
    /// Moves the marker under the cursor one place up
    MoveMarkerUp,
    /// Moves the marker under the cursor one place down
    MoveMarkerDown,
    /// Ejects the disk under the cursor: unmounts it, and powers it off when it can be pulled out
    EjectDevice,
]);

counted_actions!(sidebar; SelectNext, SelectPrev);

/// A marker being dragged to another place of the list.
pub struct DraggedMarker {
    pub id: MarkerId,
}

/// Which side of a marker a dragged one would go.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DropSide {
    Above,
    Below,
}

/// What the cursor can be on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SidebarEntry {
    Marker(MarkerId),
    /// The index of the disk
    Device(usize),
}

pub struct Sidebar {
    pub(crate) markers: Entity<Markers>,
    pub(crate) devices: Entity<Vec<Device>>,
    pub(crate) input_state: Entity<InputState>,
    pub(crate) config: Entity<Config>,
    focus_handle: FocusHandle,
    /// `None` until the cursor first moves: the first entry
    cursor: Option<SidebarEntry>,
    /// Where the cursor was: it stays there when its entry goes away
    cursor_index: usize,
    /// Of the markers' list, which scrolls when the markers don't fit
    pub(crate) markers_scroll: ScrollHandle,
    /// Where the marker being dragged would go: next to this marker
    pub(crate) drop_target: Option<(MarkerId, DropSide)>,
}

impl EventEmitter<ItemsDropped> for Sidebar {}

impl Sidebar {
    pub fn new(cx: &mut Context<Self>) -> Self {
        let markers = cx.state().markers.clone();
        cx.observe(&markers, |this, _, cx| this.sync_cursor(cx)).detach();
        let devices = cx.state().devices.clone();
        cx.observe(&devices, |this, _, cx| this.sync_cursor(cx)).detach();
        // To show the letters while a marker is being chosen
        let input_state = input::input_state(cx);
        cx.observe(&input_state, |_, _, cx| cx.notify()).detach();
        let config = cx.state().config.clone();
        cx.observe(&config, |_, _, cx| cx.notify()).detach();
        Self {
            markers,
            devices,
            input_state,
            config,
            focus_handle: cx.focus_handle(),
            cursor: None,
            cursor_index: 0,
            markers_scroll: ScrollHandle::new(),
            drop_target: None,
        }
    }

    /// The markers, then the disks.
    fn entries(&self, cx: &App) -> Vec<SidebarEntry> {
        let markers = self.markers.read(cx).iter().map(|marker| SidebarEntry::Marker(marker.id));
        let devices = (0..self.devices.read(cx).len()).map(SidebarEntry::Device);
        markers.chain(devices).collect()
    }

    /// The place of the cursor in `entries`: that of its entry, or where it
    /// was when its entry is gone. `None` when there are no entries.
    fn cursor_position(&self, entries: &[SidebarEntry]) -> Option<usize> {
        let last = entries.len().checked_sub(1)?;
        let position = self.cursor.and_then(|cursor| entries.iter().position(|entry| *entry == cursor));
        Some(position.unwrap_or(self.cursor_index.min(last)))
    }

    /// The entry under the cursor.
    pub(crate) fn cursor_entry(&self, cx: &App) -> Option<SidebarEntry> {
        let entries = self.entries(cx);
        self.cursor_position(&entries).map(|position| entries[position])
    }

    /// Puts the cursor on the entry at `position`, scrolling to it.
    fn move_cursor(&mut self, position: usize, entries: &[SidebarEntry], cx: &mut Context<Self>) {
        let Some(entry) = entries.get(position) else { return };
        self.cursor = Some(*entry);
        self.cursor_index = position;
        // The markers come first: their place in the list is their place in the entries
        if let SidebarEntry::Marker(_) = entry {
            self.markers_scroll.scroll_to_item(position);
        }
        cx.notify();
    }

    /// Follows the markers and disks as they change: the cursor keeps its
    /// entry, or its place when the entry is gone.
    fn sync_cursor(&mut self, cx: &mut Context<Self>) {
        let entries = self.entries(cx);
        match self.cursor_position(&entries) {
            Some(position) if self.cursor.is_some() => self.move_cursor(position, &entries, cx),
            _ => cx.notify(),
        }
    }

    fn select_next(&mut self, action: &SelectNext, _: &mut Window, cx: &mut Context<Self>) {
        let entries = self.entries(cx);
        if let Some(position) = self.cursor_position(&entries) {
            let last = entries.len() - 1;
            self.move_cursor(position.saturating_add(action.count).min(last), &entries, cx);
        }
    }

    fn select_prev(&mut self, action: &SelectPrev, _: &mut Window, cx: &mut Context<Self>) {
        let entries = self.entries(cx);
        if let Some(position) = self.cursor_position(&entries) {
            self.move_cursor(position.saturating_sub(action.count), &entries, cx);
        }
    }

    fn go_top(&mut self, _: &GoToTop, _: &mut Window, cx: &mut Context<Self>) {
        let entries = self.entries(cx);
        self.move_cursor(0, &entries, cx);
    }

    fn go_bottom(&mut self, _: &GoToBottom, _: &mut Window, cx: &mut Context<Self>) {
        let entries = self.entries(cx);
        if let Some(last) = entries.len().checked_sub(1) {
            self.move_cursor(last, &entries, cx);
        }
    }

    fn open(&mut self, _: &Open, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(entry) = self.cursor_entry(cx) {
            self.open_entry(entry, window, cx);
        }
    }

    /// Opens the entry in the current tab, with the cursor on it. When the
    /// sidebar has the focus, it goes to the folder: that's where the
    /// navigation goes on.
    pub(crate) fn open_entry(&mut self, entry: SidebarEntry, window: &mut Window, cx: &mut Context<Self>) {
        let entries = self.entries(cx);
        if let Some(position) = entries.iter().position(|e| *e == entry) {
            self.move_cursor(position, &entries, cx);
        }
        match entry {
            SidebarEntry::Marker(id) => {
                let path = self.markers.read(cx).iter().find(|marker| marker.id == id).map(|marker| marker.path.clone());
                if let Some(path) = path {
                    open_marker(path, cx);
                }
            }
            SidebarEntry::Device(index) => navigate_to_device(index, cx),
        }
        if self.focus_handle.contains_focused(window, cx) {
            window.dispatch_action(Box::new(FocusRight), cx);
        }
    }

    pub(crate) fn set_drop_target(&mut self, target: (MarkerId, DropSide), cx: &mut Context<Self>) {
        if self.drop_target != Some(target) {
            self.drop_target = Some(target);
            cx.notify();
        }
    }

    /// While a marker is dragged past the last one, it would go after it.
    pub(crate) fn drag_past_last_marker(&mut self, position: Point<Pixels>, cx: &mut Context<Self>) {
        let markers = self.markers.read(cx);
        let Some(last) = markers.iter().last().map(|marker| marker.id) else { return };
        let last_index = markers.iter().count() - 1;
        // The markers' rows are the items of the scrolled list
        let below_last = self.markers_scroll.bounds_for_item(last_index)
            .is_some_and(|bounds| position.y >= bounds.bottom());
        if below_last {
            self.set_drop_target((last, DropSide::Below), cx);
        }
    }

    /// Moves the dragged marker next to the drop target, with the cursor on it.
    pub(crate) fn drop_marker(&mut self, dragged: MarkerId, cx: &mut Context<Self>) {
        let Some((target, side)) = self.drop_target.take() else { return };
        self.cursor = Some(SidebarEntry::Marker(dragged));
        self.markers.update(cx, |markers, cx| {
            let position = |id| markers.iter().position(|marker| marker.id == id);
            let (Some(from), Some(to)) = (position(dragged), position(target)) else { return };
            if let Some(index) = drop_index(from, to, side) {
                markers.move_to(dragged, index, cx);
            }
        });
        cx.notify();
    }

    /// Puts the cursor on the marker and opens its menu.
    pub(crate) fn open_marker_menu(&mut self, entry: SidebarEntry, position: Point<Pixels>, window: &mut Window, cx: &mut Context<Self>) {
        let entries = self.entries(cx);
        if let Some(index) = entries.iter().position(|e| *e == entry) {
            self.move_cursor(index, &entries, cx);
        }
        let menu: Vec<(SharedString, Box<dyn Action>)> = vec![
            ("Change icon".into(), Box::new(ChangeMarkerIcon)),
            ("Delete marker".into(), Box::new(DeleteMarker)),
        ];
        show_context_menu(menu, &self.focus_handle, position, window, cx);
    }

    /// Puts the cursor on the disk and opens its menu, when it has anything to do.
    pub(crate) fn open_device_menu(&mut self, index: usize, position: Point<Pixels>, window: &mut Window, cx: &mut Context<Self>) {
        let entry = SidebarEntry::Device(index);
        let entries = self.entries(cx);
        if let Some(position) = entries.iter().position(|e| *e == entry) {
            self.move_cursor(position, &entries, cx);
        }
        let Some(device) = self.devices.read(cx).get(index) else { return };
        let menu: Vec<(SharedString, Box<dyn Action>)> = match device.mount_point {
            // Like a click: mounts it and enters it
            None => vec![("Mount".into(), Box::new(Open))],
            Some(_) if device.ejectable => vec![("Eject".into(), Box::new(EjectDevice))],
            Some(_) => return,
        };
        show_context_menu(menu, &self.focus_handle, position, window, cx);
    }

    fn eject_device(&mut self, _: &EjectDevice, _: &mut Window, cx: &mut Context<Self>) {
        if let Some(SidebarEntry::Device(index)) = self.cursor_entry(cx) {
            eject_device(index, cx);
        }
    }

    fn delete_marker(&mut self, _: &DeleteMarker, _: &mut Window, cx: &mut Context<Self>) {
        if let Some(SidebarEntry::Marker(id)) = self.cursor_entry(cx) {
            self.markers.update(cx, |markers, cx| markers.remove(id, cx));
        }
    }

    fn change_marker_icon(&mut self, _: &ChangeMarkerIcon, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(SidebarEntry::Marker(id)) = self.cursor_entry(cx) {
            show_icon_picker(id, window, cx);
        }
    }

    fn move_marker_up(&mut self, _: &MoveMarkerUp, _: &mut Window, cx: &mut Context<Self>) {
        self.move_marker(-1, cx);
    }

    fn move_marker_down(&mut self, _: &MoveMarkerDown, _: &mut Window, cx: &mut Context<Self>) {
        self.move_marker(1, cx);
    }

    /// Moves the marker under the cursor `offset` places, as far as the list
    /// goes; the cursor follows it.
    fn move_marker(&mut self, offset: isize, cx: &mut Context<Self>) {
        let Some(SidebarEntry::Marker(id)) = self.cursor_entry(cx) else { return };
        // Fixed, so that the cursor follows the marker and not its old place
        self.cursor = Some(SidebarEntry::Marker(id));
        self.markers.update(cx, |markers, cx| {
            let Some(index) = markers.iter().position(|marker| marker.id == id) else { return };
            let target = index.saturating_add_signed(offset);
            markers.move_to(id, target, cx);
        });
    }

    /// Whether the cursor is shown on `entry`: only while the sidebar has the focus.
    pub(crate) fn shows_cursor_on(&self, entry: SidebarEntry, window: &Window, cx: &App) -> bool {
        self.focus_handle.contains_focused(window, cx) && self.cursor_entry(cx) == Some(entry)
    }
}

/// Where a marker at `from` goes, in the list without it, when dropped on
/// `side` of the marker at `to`; `None` when it stays where it is.
fn drop_index(from: usize, to: usize, side: DropSide) -> Option<usize> {
    if from == to {
        return None;
    }
    // Taking the marker out shifts the ones after it up by one
    let to = if to > from { to - 1 } else { to };
    let index = match side {
        DropSide::Above => to,
        DropSide::Below => to + 1,
    };
    (index != from).then_some(index)
}

impl Focusable for Sidebar {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus_handle.clone()
    }
}

impl Render for Sidebar {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = *cx.theme();
        // A drag ended elsewhere, or let go outside the markers
        if !cx.has_active_drag() {
            self.drop_target = None;
        }
        div()
            .key_context(KEY_CONTEXT)
            .track_focus(&self.focus_handle)
            .on_action(cx.listener(Self::select_next))
            .on_action(cx.listener(Self::select_prev))
            .on_action(cx.listener(Self::go_top))
            .on_action(cx.listener(Self::go_bottom))
            .on_action(cx.listener(Self::open))
            .on_action(cx.listener(Self::delete_marker))
            .on_action(cx.listener(Self::change_marker_icon))
            .on_action(cx.listener(Self::move_marker_up))
            .on_action(cx.listener(Self::move_marker_down))
            .on_action(cx.listener(Self::eject_device))
            .max_w(px(200.0))
            .flex_none()
            .min_h_0()
            .flex()
            .flex_col()
            .overflow_hidden()
            .border_x_1()
            .border_t_1()
            .border_color(theme.border)
            .child(markers_section(self, window, cx))
            .child(devices_section(self, window, cx))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_dropped_marker_goes_on_the_side_of_the_target() {
        // [a, b, c, d]: b dropped above d gives [a, c, b, d]
        assert_eq!(drop_index(1, 3, DropSide::Above), Some(2));
        assert_eq!(drop_index(1, 3, DropSide::Below), Some(3));
        // d dropped above a gives [d, a, b, c]
        assert_eq!(drop_index(3, 0, DropSide::Above), Some(0));
        assert_eq!(drop_index(3, 0, DropSide::Below), Some(1));
        // Next to its own place, or on itself, it stays
        assert_eq!(drop_index(1, 2, DropSide::Above), None);
        assert_eq!(drop_index(1, 0, DropSide::Below), None);
        assert_eq!(drop_index(1, 1, DropSide::Above), None);
        assert_eq!(drop_index(1, 1, DropSide::Below), None);
    }
}
