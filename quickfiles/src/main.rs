// On Windows the window opens without a console; quickfiles.com (src/bin/quickfiles_launcher.rs)
// is the one a terminal runs, and console::attach gives this exe that terminal
#![cfg_attr(windows, windows_subsystem = "windows")]

mod console;

use std::path::{self, PathBuf};
use clap::{Parser, Subcommand, ValueEnum};
use gpui::{App, Application, Bounds, WindowBounds, WindowOptions, prelude::*, px, size, Focusable};
use quickfiles_ui::{daemon, features};
use quickfiles_ui::input;
use quickfiles_ui::assets::Assets;
use quickfiles_ui::components::AppRoot;
use quickfiles_ui::features::tabs::TabExtension;
use quickfiles_ui::structs::{AppState, Theme, Toast};
use quickfiles_ui::features::toasts::ToastExtension;
use quickfiles_core::config::Config;
use quickfiles_core::paths::{self, expand_home};
use gpui_platform::current_platform;

/// A keyboard-driven file manager.
#[derive(Parser)]
#[command(version, about)]
struct Args {
    /// Specific folder to open
    path: Option<PathBuf>,
    /// Starts with the default settings, ignoring the user's ones; changes are discarded on quit
    #[arg(long)]
    clean: bool,
    /// Runs the daemon instead of the UI; the UI starts it when needed
    #[arg(long, hide = true)]
    daemon: bool,
    /// The folder of clean mode, given by a clean UI to the daemon it starts
    #[arg(long, hide = true, requires = "daemon")]
    clean_root: Option<PathBuf>,
    #[command(subcommand)]
    command: Option<Command>,
}

#[derive(Subcommand)]
enum Command {
    /// Prints JSON values for the default configuration files (config/theme/keybinds)
    Default { file: DefaultFile },
}

#[derive(Clone, Copy, ValueEnum)]
enum DefaultFile {
    /// The configuration, config.json
    Config,
    /// A color theme, for the themes folder
    Theme,
    /// The key bindings, for keymap.json
    Keybinds,
}

fn print_default(file: DefaultFile) {
    let json = match file {
        DefaultFile::Config => Config::default().to_json(),
        DefaultFile::Theme => Theme::default().to_json(),
        DefaultFile::Keybinds => Ok(input::default_keymap_json()),
    };
    match json {
        Ok(json) => println!("{json}"),
        Err(e) => {
            eprintln!("Could not write the default JSON: {e}");
            std::process::exit(1);
        }
    }
}

fn main() {
    // The daemon writes to its log file, and stays out of the terminal's Ctrl+C
    if !std::env::args_os().any(|arg| arg == "--daemon") {
        console::attach();
    }
    quickfiles_core::logging::init();
    let args = Args::parse();

    // This starts the daemon section of the executable
    if args.daemon {
        if let Some(root) = args.clean_root {
            paths::use_clean_root(root);
        }
        if let Err(e) = quickfiles_daemon::run() {
            log::error!("The daemon stopped: {e}");
            std::process::exit(1);
        }
        return;
    }

    if let Some(Command::Default { file }) = args.command {
        print_default(file);
        return;
    }
    
    // This continue to the ui section
    // Before anything reads the user's folders
    if args.clean {
        paths::use_clean_root(paths::new_clean_root());
    }
    // While the UI gets ready; after the clean root, which names the socket
    let connecting = daemon::connect();
    let folder = args.path.as_deref().and_then(command_line_folder);

    Application::with_platform(current_platform(false))
        .with_assets(Assets)
        .run(move |cx: &mut App| {
            features::toasts::init(cx);
            input::init(cx);
            daemon::init(connecting, cx);
            features::init(cx);

            let bounds = Bounds::centered(None, size(px(1000.), px(700.)), cx);

            let config = Config::load().unwrap_or_else(|e| {
                log::warn!("Ignoring the configuration file: {e}");
                cx.toast(Toast::warning("The configuration has problems: using the default one").details(e.to_string()).persistent());
                Config::default()
            });
            features::themes::init(config.theme.as_deref(), cx);
            features::version::notify_version_change(cx);
            let folder = folder.unwrap_or_else(|| config.start_folder());
            let app_state = AppState::new(config, folder, cx);
            cx.set_global(app_state);
            // Only in the build of `cargo perf`
            #[cfg(feature = "profiling")]
            features::profiling::init(cx);

            // The folder of the last active tab goes to stdout on quit,
            // so a shell can follow it: cd "$(quickfiles)"
            cx.on_app_quit(|cx| {
                println!("{}", cx.get_cur_tab().read(cx).path().display());
                paths::remove_clean_root();
                async {}
            }).detach();

            let window = cx.open_window(
                WindowOptions {
                    window_bounds: Some(WindowBounds::Windowed(bounds)),
                    ..Default::default()
                },
                |win, cx| {
                    let app_root = cx.new(|cx| AppRoot::new(win, cx));
                    win.focus(&app_root.focus_handle(cx), cx);
                    app_root
                },
            );
            // Dropping the task would cancel the window
            cx.spawn(async move |_| {
                if let Err(e) = window.await {
                    log::error!("The window could not be opened: {e:#}");
                    std::process::exit(1);
                }
            }).detach();
        });
}

fn command_line_folder(path: &std::path::Path) -> Option<PathBuf> {
    // The shell doesn't expand "~" in quotes ("~/Documents")
    let path = expand_home(&path.to_string_lossy());
    let path = match path::absolute(&path) {
        Ok(path) => path,
        Err(e) => {
            log::warn!("Ignoring the path {}: {e}", path.display());
            return None;
        }
    };
    if !path.is_dir() {
        log::warn!("Ignoring the path {}: it is not a folder", path.display());
        return None;
    }
    Some(path)
}
