//! The user's icons: read from the icons folder at startup and on each
//! configuration reload, they take the place of the application's icons with
//! the same name. An icon already drawn keeps its old look until the app
//! restarts: GPUI keeps it drawn by its name.

use gpui::App;
use quickfiles_core::paths::icons_dir;
use crate::assets::load_user_icons;
use crate::features::toasts::ToastExtension;
use crate::structs::Toast;

/// Reads the user's icons, telling the problems in a toast.
pub fn load(cx: &mut App) {
    let dir = icons_dir();
    let problems = load_user_icons(dir.as_deref());
    if let Some(e) = problems.folder_error {
        let dir = dir.map(|dir| dir.display().to_string()).unwrap_or_default();
        log::warn!("Could not read the icons folder {dir}: {e}");
        cx.toast(Toast::warning("Could not read the icons folder").details(format!("{dir}: {e}")).persistent());
    }
    if !problems.invalid_files.is_empty() {
        let message = format!("Ignored {} invalid icons", problems.invalid_files.len());
        cx.toast(Toast::warning(message).details(problems.invalid_files.join("\n")).persistent());
    }
}
