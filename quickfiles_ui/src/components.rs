mod breadcrumbs;
mod crumb;
mod app_root;
mod item_list;
mod item;
mod sidebar;
mod statusbar;
mod tab_list;
mod tab_layout;
pub(crate) mod current_folder;
mod parent_folder;
mod markers_panel;
mod devices_panel;
mod sidebar_section;
mod key_hint;
pub(crate) mod preview;

pub use breadcrumbs::Breadcrumbs;
pub use crumb::Crumb;
pub use app_root::AppRoot;
pub use item::Item;
pub use sidebar::Sidebar;
pub use statusbar::StatusBar;
pub use tab_list::{TabList, tab_list};
pub use tab_layout::TabLayout;
pub use markers_panel::MarkersPanel;
pub use devices_panel::DevicesPanel;
pub use sidebar_section::SidebarSection;
pub use key_hint::KeyHint;

/// Callback of a component event, like a click on one of its rows.
pub type EventHandler<E> = std::sync::Arc<dyn Fn(E, &mut gpui::Window, &mut gpui::App) + 'static>;
