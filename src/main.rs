mod keybinds;
mod assets;
mod colors;
mod structs;
mod components;
mod features;

use gpui::{App, Application, Bounds, Focusable, WindowBounds, WindowOptions, prelude::*, px, size};
use keybinds::bind_keys;
use assets::Assets;
use components::AppRoot;
use std::env::home_dir;
use features::tabs::TabExtension;

use crate::structs::AppState;

fn main() {
    Application::new()
        .with_assets(Assets)
        .run(|cx: &mut App| {
            bind_keys(cx);
    
            let bounds = Bounds::centered(None, size(px(800.), px(500.)), cx);
            
            let home_path = home_dir().expect("Could not get the user home directory");
            let app_state = AppState::new(cx);
            cx.set_global(app_state);
            cx.change_cur_path(Some(home_path));
    
            let _window = cx.open_window(
                WindowOptions {
                    window_bounds: Some(WindowBounds::Windowed(bounds)),
                    ..Default::default()
                },
                |win, cx| {
                    let app_root = cx.new(|cx| AppRoot::new(cx));
                    win.focus(&app_root.focus_handle(cx));
                    app_root
                }
            ).unwrap();
    
            // focus the correct pane
        });
}
