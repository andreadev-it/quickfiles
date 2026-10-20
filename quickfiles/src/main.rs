use gpui::{App, Application, Bounds, WindowBounds, WindowOptions, prelude::*, px, size, Focusable};
use quickfiles_ui::features::markers;
use quickfiles_ui::input;
use quickfiles_ui::assets::Assets;
use quickfiles_ui::components::AppRoot;
use quickfiles_ui::features::tabs::TabExtension;
use quickfiles_ui::structs::AppState;
use quickfiles_core::config::Config;
use gpui_platform::current_platform;

fn main() {
    Application::with_platform(current_platform(false))
        .with_assets(Assets)
        .run(|cx: &mut App| {
            input::init(cx);
            markers::init(cx);

            let bounds = Bounds::centered(None, size(px(800.), px(500.)), cx);

            let config = Config::load().unwrap_or_else(|e| {
                eprintln!("Ignoring the configuration file: {e}");
                Config::default()
            });
            let start_folder = config.start_folder();
            let app_state = AppState::new(config, cx);
            cx.set_global(app_state);
            cx.change_cur_path(start_folder);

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
