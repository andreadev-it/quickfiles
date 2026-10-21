pub mod files;
pub mod tabs;
pub mod markers;
pub mod devices;
pub mod sidebar;
pub mod relative_numbers;

/// Registers the app-wide actions of every feature.
pub fn init(cx: &mut gpui::App) {
    tabs::init(cx);
    markers::init(cx);
    sidebar::init(cx);
    relative_numbers::init(cx);
}
