use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use quickfiles_core::config::Config;
use quickfiles_core::devices::Device;
use gpui::{App, AppContext, BorrowAppContext, Entity, Global};
use uuid::Uuid;
use crate::daemon;
use crate::structs::{Clipboard, ClipboardOperation, Markers, TabData};

pub struct AppState {
    pub tabs: Vec<Entity<TabData>>,
    pub curtab: Entity<Uuid>,
    pub markers: Entity<Markers>,
    /// The disks, mounted or not, asked to the daemon at startup, each time
    /// the sidebar is shown, after one is mounted or ejected, and when the
    /// daemon tells they changed
    pub devices: Entity<Vec<Device>>,
    pub sidebar_visible: Entity<bool>,
    pub relative_numbers: Entity<bool>,
    pub show_hidden: Entity<bool>,
    pub show_size: Entity<bool>,
    pub show_date: Entity<bool>,
    /// Shared by the tabs, to paste in one the items cut or copied in another
    pub clipboard: Entity<Option<Clipboard>>,
    /// The user's configuration
    pub config: Entity<Config>,
}

impl Global for AppState {}

impl AppState {
    pub fn new(config: Config, folder: PathBuf, cx: &mut App) -> Self {
        let tab = cx.new(|_| TabData::new(folder, config.sort));
        let id = tab.read(cx).id();
        let devices = cx.new(|_| Vec::new());
        refresh_devices(&devices, cx);

        Self {
            tabs: vec![tab],
            curtab: cx.new(|_| id),
            markers: cx.new(|cx| Markers::load(cx)),
            devices,
            sidebar_visible: cx.new(|_| config.sidebar.visible),
            relative_numbers: cx.new(|_| config.relative_numbers),
            show_hidden: cx.new(|_| config.show_hidden),
            show_size: cx.new(|_| config.show_size),
            show_date: cx.new(|_| config.show_date),
            clipboard: cx.new(|_| None),
            config: cx.new(|_| config),
        }
    }
    
    pub fn cur_tab(&self, cx: &App) -> Entity<TabData> {
        let id = self.curtab.read(cx);
        self.tabs
            .iter()
            .find(|t| t.read(cx).id() == *id)
            .expect("In no case there should be an app without and active tab.")
            .clone()
    }
    
    pub fn add_tab(&mut self, path: PathBuf, cx: &mut App) -> Entity<TabData> {
        let tab = TabData::new(path, self.config.read(cx).sort);
        let new_tab = cx.new(|_| tab);
        self.tabs.push(new_tab.clone());
        new_tab
    }
    
    pub fn remove_tab(&mut self, tab_id: &Uuid, cx: &mut App) {
        if self.tabs.len() == 1 {
            return;
        }
        
        // checks that the id is in the tab list
        let Some(idx) = self.tabs.iter().position(|t| t.read(cx).id() == *tab_id) else {
            return;
        };
        
        self.tabs.remove(idx);

        if *self.curtab.read(cx) == *tab_id {
            // There were at least two tabs, so at least one is left
            let next_id = self.tabs.get(idx).or(self.tabs.last()).unwrap().read(cx).id();
            self.set_cur_tab(next_id, cx);
        }
    }

    pub fn set_cur_tab(&self, tab_id: Uuid, cx: &mut App) {
        self.curtab.update(cx, |id, cx| {
            *id = tab_id;
            cx.notify();
        });
    }

    /// Makes current the tab `offset` places after the current one (before
    /// when negative), wrapping around at the ends of the list.
    pub fn select_tab_by_offset(&self, offset: isize, cx: &mut App) {
        let cur_id = *self.curtab.read(cx);
        let Some(idx) = self.tabs.iter().position(|t| t.read(cx).id() == cur_id) else {
            return;
        };
        let target = (idx as isize + offset).rem_euclid(self.tabs.len() as isize) as usize;
        if let Some(tab) = self.tabs.get(target) {
            let target_id = tab.read(cx).id();
            self.set_cur_tab(target_id, cx);
        }
    }

    /// Asks the daemon for the disks again.
    pub fn refresh_devices(&self, cx: &mut App) {
        refresh_devices(&self.devices, cx);
    }

    pub fn toggle_sidebar(&self, cx: &mut App) {
        let visible = self.sidebar_visible.update(cx, |visible, cx| {
            *visible = !*visible;
            cx.notify();
            *visible
        });
        // Disks change while the app runs
        if visible {
            refresh_devices(&self.devices, cx);
        }
    }

    /// Replaces the clipboard's content; no paths empty it.
    pub fn set_clipboard(&self, operation: ClipboardOperation, paths: BTreeSet<PathBuf>, cx: &mut App) {
        self.clipboard.update(cx, |clipboard, cx| {
            *clipboard = (!paths.is_empty()).then_some(Clipboard { operation, paths });
            cx.notify();
        });
    }

    pub fn clear_clipboard(&self, cx: &mut App) {
        self.clipboard.update(cx, |clipboard, cx| {
            if clipboard.take().is_some() {
                cx.notify();
            }
        });
    }

    pub fn remove_from_clipboard(&self, path: &Path, cx: &mut App) {
        self.clipboard.update(cx, |clipboard, cx| {
            let Some(content) = clipboard else { return };
            if content.paths.remove(path) {
                if content.paths.is_empty() {
                    *clipboard = None;
                }
                cx.notify();
            }
        });
    }

    /// Replaces the configuration with one read again from the file. The
    /// settings copied out of it at startup take its values again; the sort
    /// applies to the tabs opened from now on.
    pub fn apply_config(&self, config: Config, cx: &mut App) {
        set_value_and_notify(&self.sidebar_visible, config.sidebar.visible, cx);
        set_value_and_notify(&self.relative_numbers, config.relative_numbers, cx);
        set_value_and_notify(&self.show_hidden, config.show_hidden, cx);
        set_value_and_notify(&self.show_size, config.show_size, cx);
        set_value_and_notify(&self.show_date, config.show_date, cx);
        if config.sidebar.visible {
            refresh_devices(&self.devices, cx);
        }
        // Updated in place: the views keep and observe this same entity
        self.config.update(cx, |current, cx| {
            *current = config;
            cx.notify();
        });
    }

    pub fn toggle_relative_numbers(&self, cx: &mut App) {
        self.relative_numbers.update(cx, |enabled, cx| {
            *enabled = !*enabled;
            cx.notify();
        })
    }

    pub fn toggle_hidden(&self, cx: &mut App) {
        self.show_hidden.update(cx, |shown, cx| {
            *shown = !*shown;
            cx.notify();
        })
    }

    pub fn toggle_size_column(&self, cx: &mut App) {
        self.show_size.update(cx, |shown, cx| {
            *shown = !*shown;
            cx.notify();
        })
    }

    pub fn toggle_date_column(&self, cx: &mut App) {
        self.show_date.update(cx, |shown, cx| {
            *shown = !*shown;
            cx.notify();
        })
    }
}

pub trait StateExtension {
    fn state(&self) -> &AppState;
    fn update_state<R>(&mut self, f: impl FnOnce(&mut AppState, &mut App) -> R) -> R;
}

impl StateExtension for App {
    fn state(&self) -> &AppState {
        self.global::<AppState>()
    }

    fn update_state<R>(&mut self, f: impl FnOnce(&mut AppState, &mut App) -> R) -> R {
        self.update_global::<AppState, _>(f)
    }
}

/// Notifies the observers only when the value changes.
fn set_value_and_notify<T: PartialEq + 'static>(entity: &Entity<T>, value: T, cx: &mut App) {
    entity.update(cx, |current, cx| {
        if *current != value {
            *current = value;
            cx.notify();
        }
    });
}

fn refresh_devices(devices: &Entity<Vec<Device>>, cx: &mut App) {
    let devices = devices.downgrade();
    cx.spawn(async move |cx| {
        let list = daemon::list_devices(cx).await;
        let _ = devices.update(cx, |devices, cx| {
            *devices = list;
            cx.notify();
        });
    }).detach();
}
