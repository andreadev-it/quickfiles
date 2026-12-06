//! Greets the user on the first run, and tells what changed after an update.

use gpui::App;
use quickfiles_core::version::{VersionChange, record_version};
use crate::features::help::OpenHelp;
use crate::features::toasts::ToastExtension;
use crate::structs::Toast;

const VERSION: &str = env!("CARGO_PKG_VERSION");
const RELEASES_URL: &str = "https://github.com/andreadev-it/quickfiles/releases/tag";

/// At start: a welcome toast the first time, one with a link to the changelog after an update.
pub fn notify_version_change(cx: &mut App) {
    match record_version(VERSION) {
        VersionChange::FirstRun => cx.toast(
            Toast::info("Welcome to quickfiles!")
                .details("Get started learning the various keybinds")
                // Like the help button of the status bar
                .action("Show keybinds", |window, cx| window.dispatch_action(Box::new(OpenHelp), cx))
                .persistent(),
        ),
        VersionChange::Updated { from } => cx.toast(
            Toast::info("Quickfiles has been updated")
                .details(format!("from v{from} to v{VERSION}"))
                .action("View changelog", |_, cx| cx.open_url(&format!("{RELEASES_URL}/v{VERSION}")))
                .persistent(),
        ),
        VersionChange::Unchanged => {}
    }
}
