mod keybinds;
mod assets;
mod components;
mod colors;
mod structs;

use gpui::{prelude::*, px, size, App, Application, Bounds, WindowBounds, WindowOptions};
use keybinds::bind_keys;
use assets::Assets;
use components::AppLayout;
use std::env::home_dir;

use crate::structs::AppState;

fn main() {
    Application::new().with_assets(Assets).run(|cx: &mut App| {
        bind_keys(cx);

        let bounds = Bounds::centered(None, size(px(800.), px(500.)), cx);
        let home_path = home_dir().expect("Could not get the user home directory");
        let mut app_state = AppState::new(cx);
        app_state.add_tab(home_path, cx);
        cx.set_global(app_state);

        let _window = cx.open_window(
            WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(bounds)),
                ..Default::default()
            },
            |_win, cx| cx.new(|cx| AppLayout::new(cx))
        ).unwrap();

        // focus the correct pane
    });
}
