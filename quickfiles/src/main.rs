use gpui::{App, Application, Bounds, WindowBounds, WindowOptions, prelude::*, px, size, Focusable};
use quickfiles_ui::features::markers;
use quickfiles_ui::input;
use quickfiles_ui::assets::Assets;
use quickfiles_ui::components::AppRoot;
use quickfiles_ui::features::tabs::TabExtension;
use quickfiles_ui::structs::AppState;
use std::env::home_dir;
use gpui_platform::current_platform;

fn main() {
    Application::with_platform(current_platform(false))
        .with_assets(Assets)
        .run(|cx: &mut App| {
            input::init(cx);
            markers::init(cx);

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
                    let app_root = cx.new(AppRoot::new);
                    win.focus(&app_root.focus_handle(cx), cx);
                    app_root
                },
            )
            .unwrap();
        });
}
