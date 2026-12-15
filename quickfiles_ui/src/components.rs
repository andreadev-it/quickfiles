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
mod text_input;
mod search;
mod icon;
mod progress_bar;
mod progress_ring;
mod spinner;
mod drag_preview;
mod toast_list;
mod picker;
mod text_tooltip;
mod item_tooltip;
mod confirm_dialog;
mod context_menu;
mod button;
mod help_dialog;
mod device_tooltip;
mod operations_popup;

pub use breadcrumbs::Breadcrumbs;
pub use crumb::Crumb;
pub use app_root::{AppRoot, ModalDismissed};
pub use item::Item;
pub use sidebar::{DraggedMarker, DropSide, Sidebar, SidebarEntry};
pub use statusbar::StatusBar;
pub use tab_list::{TabList, tab_list};
pub use tab_layout::TabLayout;
pub use markers_panel::markers_section;
pub use devices_panel::devices_section;
pub use sidebar_section::SidebarSection;
pub use key_hint::KeyHint;
pub use text_input::{KeyNotUsed, TextChanged, TextInput};
pub use icon::{Icon, icon, icon_exists, icon_names};
pub use progress_bar::ProgressBar;
pub use progress_ring::ProgressRing;
pub use operations_popup::{OperationsDismissed, OperationsPopup};
pub use spinner::{Spinner, spinner};
pub use text_tooltip::{TextTooltip, text_tooltip, tooltip_box, unless_modal};
pub use item_tooltip::{ItemTooltip, item_tooltip};
pub use drag_preview::{DragPreview, drag_preview};
pub use toast_list::TOAST_SLIDE_DURATION;
pub use picker::{AfterAction, OrderStrategy, Picker, PickerAction, PickerDelegate, highlighted_text, secondary_text};
pub use confirm_dialog::{ConfirmDialog, show_confirm_dialog};
pub use context_menu::{ContextMenu, show_context_menu};
pub use button::{Button, ButtonVariant, button};
pub use help_dialog::HelpDialog;
pub use search::{EnterFolderRequested, ParentFolderRequested, ReplaceRequested, Search, SearchChanged, SearchConfirmed, SearchDismissed};
pub use device_tooltip::{DeviceTooltip, device_tooltip};

/// Called each time something happens, like a row clicked: shared by all the
/// elements that can report it.
pub type EventHandler<E> = std::sync::Arc<dyn Fn(E, &mut gpui::Window, &mut gpui::App) + 'static>;

/// Run once at most, like the Yes of a dialog or the button of a toast: it
/// can consume what it captured.
pub type OneShotHandler = Box<dyn FnOnce(&mut gpui::Window, &mut gpui::App)>;
