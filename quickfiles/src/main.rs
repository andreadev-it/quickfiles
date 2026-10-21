use std::path::{self, PathBuf};
use clap::Parser;
use gpui::{App, Application, Bounds, WindowBounds, WindowOptions, prelude::*, px, size, Focusable};
use quickfiles_ui::features::markers;
use quickfiles_ui::input;
use quickfiles_ui::assets::Assets;
use quickfiles_ui::components::AppRoot;
use quickfiles_ui::features::tabs::TabExtension;
use quickfiles_ui::structs::AppState;
use quickfiles_core::config::Config;
use quickfiles_core::paths::expand_home;
use gpui_platform::current_platform;

/// A keyboard-driven file manager.
#[derive(Parser)]
#[command(version, about)]
struct Args {
    /// Specific folder to open
    path: Option<PathBuf>,
}

fn main() {
    let args = Args::parse();
    let folder = args.path.as_deref().and_then(command_line_folder);

    Application::with_platform(current_platform(false))
        .with_assets(Assets)
        .run(move |cx: &mut App| {
            input::init(cx);
            markers::init(cx);

            let bounds = Bounds::centered(None, size(px(800.), px(500.)), cx);

            let config = Config::load().unwrap_or_else(|e| {
                eprintln!("Ignoring the configuration file: {e}");
                Config::default()
            });
            // The command line wins over the configuration
            let folder = folder.unwrap_or_else(|| config.start_folder());
            let app_state = AppState::new(config, folder, cx);
            cx.set_global(app_state);

            // The folder of the last active tab goes to stdout on quit,
            // so a shell can follow it: cd "$(quickfiles)"
            cx.on_app_quit(|cx| {
                println!("{}", cx.get_cur_tab().read(cx).path().display());
                async {}
            }).detach();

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

/// The folder given on the command line, absolute. "~" is expanded here too,
/// for when the shell doesn't do it (as in "~/Documents" in quotes).
/// A path that is not a folder is reported and ignored.
fn command_line_folder(path: &std::path::Path) -> Option<PathBuf> {
    let path = expand_home(&path.to_string_lossy());
    let path = match path::absolute(&path) {
        Ok(path) => path,
        Err(e) => {
            eprintln!("Ignoring the path {}: {e}", path.display());
            return None;
        }
    };
    if !path.is_dir() {
        eprintln!("Ignoring the path {}: it is not a folder", path.display());
        return None;
    }
    Some(path)
}
