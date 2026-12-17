pub mod files;
pub mod filter;
pub mod tabs;
pub mod markers;
pub mod devices;
pub mod sidebar;
pub mod focus;
pub mod relative_numbers;
pub mod hidden_files;
pub mod columns;
pub mod config;
pub mod fuzzy;
pub mod file_picker;
pub mod folder_picker;
pub mod themes;
pub mod command_palette;
pub mod help;
pub mod icons;
pub mod images;
pub mod open_with;
pub mod operations;
pub mod recent;
#[cfg(feature = "profiling")]
pub mod profiling;

pub fn init(cx: &mut gpui::App) {
    tabs::init(cx);
    markers::init(cx);
    devices::init(cx);
    relative_numbers::init(cx);
    hidden_files::init(cx);
    columns::init(cx);
    config::init(cx);
    icons::load(cx);
}
pub mod execute;
pub mod transfer;
pub mod toasts;
pub mod version;
