//! Reading the configuration file, the keymap and the user's icons again while the app runs.
//! The window that reloads them tells the others through the daemon, so they
//! read them too.

use gpui::{App, actions};
use quickfiles_core::config::Config;
use quickfiles_core::protocol::AppEvent;
use crate::{daemon, input};
use crate::features::{icons, themes};
use crate::features::toasts::ToastExtension;
use crate::structs::{StateExtension, Toast};

actions!(quickfiles, [ReloadConfig]);

pub fn init(cx: &mut App) {
    cx.on_action(reload_config_action);
    daemon::on_event(cx, |event, cx| {
        if event == AppEvent::ConfigReloaded {
            // The file was already found fine where the reload was asked;
            // a problem here is only logged, not shown in every window
            if let Err(e) = reload_config(cx) {
                log::error!("Could not reload the configuration: {e}");
            }
        }
    });
}

fn reload_config_action(_: &ReloadConfig, cx: &mut App) {
    match reload_config(cx) {
        Ok(()) => {
            daemon::broadcast(AppEvent::ConfigReloaded, cx);
            cx.toast(Toast::info("Configuration reloaded"));
        }
        Err(e) => {
            log::error!("Could not reload the configuration: {e}");
            cx.toast(Toast::error("Could not reload the configuration").details(e.to_string()));
        }
    }
}

/// Reads the configuration file and applies it to this window, theme
/// included; with an error, the configuration in use is kept. The keymap is
/// read again too, falling back to the default one on its own errors, and so
/// are the user's icons.
fn reload_config(cx: &mut App) -> Result<(), quickfiles_core::config::ConfigError> {
    let config = Config::load()?;
    input::reload_keymap(cx);
    icons::load(cx);
    // The markers whose icon came or went are drawn again
    cx.refresh_windows();
    themes::reload(config.theme.as_deref(), cx);
    cx.update_state(|state, cx| state.apply_config(config, cx));
    Ok(())
}
