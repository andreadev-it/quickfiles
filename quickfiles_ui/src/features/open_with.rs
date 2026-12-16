//! "Open with" (`O`): a picker of the applications that open the current
//! file, the default one first or, if the configuration asks for it, the
//! system's own dialog.
//!
//! What depends on the system is in `system`: the applications, opening files
//! with one of them, and the dialog. Its functions block, so they run on
//! threads of their own.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use gpui::{AnyElement, App, AppContext, AsyncApp, Entity, ParentElement, Pixels, RenderImage, SharedString, Styled, WeakEntity, Window, div, img, prelude::*, px};
use quickfiles_core::config::OpenWithDialog;
use crate::components::{AppRoot, OrderStrategy, Picker, PickerDelegate, highlighted_text, icon, secondary_text};
use crate::features::fuzzy::{FuzzyMatch, highlight_ranges};
use crate::features::images::{drop_image, render_image};
use crate::features::toasts::{ToastExtension, item_name};
use crate::structs::{StateExtension, ThemeExtension, Toast};

#[cfg(windows)]
#[path = "open_with/windows.rs"]
mod system;
#[cfg(not(windows))]
#[path = "open_with/unsupported.rs"]
mod system;

/// A little larger than the other icons: those of the applications have more details
const ICON_SIZE: Pixels = px(16.0);

#[derive(Debug, thiserror::Error)]
pub enum OpenWithError {
    #[cfg(not(windows))]
    #[error("not available on this system yet")]
    Unsupported,
    #[cfg(windows)]
    #[error("{0}")]
    System(#[from] ::windows::core::Error),
    #[error("{0} is no longer available")]
    AppNotFound(String),
    #[error("the system did not answer")]
    NoAnswer,
}

/// An application that can open a file.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Application {
    /// How the system tells it apart
    id: String,
    name: String,
    /// The one the system opens the file with
    is_default: bool,
    /// Where the system keeps its icon
    icon: Option<String>,
}

pub enum Choice {
    Application(Application),
    /// Looks for another one in the system's dialog
    SystemDialog,
}

/// The applications that open `file`.
pub struct OpenWithPicker {
    file: PathBuf,
    /// By the id of their application
    icons: HashMap<String, Arc<RenderImage>>,
    /// Until then, the missing icons may still arrive
    icons_loaded: bool,
}

impl OpenWithPicker {
    fn render_icon(&self, choice: &Choice, cx: &App) -> AnyElement {
        let muted = cx.theme().text_muted;
        let frame = div().flex_none().size(ICON_SIZE).flex().items_center().justify_center();
        match choice {
            Choice::SystemDialog => frame.child(icon("dots-three").color(muted)),
            Choice::Application(app) => match self.icons.get(&app.id) {
                Some(image) => frame.child(img(image.clone()).size(ICON_SIZE)),
                None => frame.when(self.icons_loaded, |el| el.child(icon("question-mark").color(muted))),
            },
        }.into_any_element()
    }
}

impl PickerDelegate for OpenWithPicker {
    type Item = Choice;

    fn title(&self) -> SharedString {
        "Open with".into()
    }

    fn match_text(&self, choice: &Choice) -> String {
        match choice {
            Choice::Application(app) => app.name.clone(),
            Choice::SystemDialog => "Other...".to_string(),
        }
    }

    fn order_strategy(&self) -> OrderStrategy {
        OrderStrategy::PreserveWhenUnfiltered
    }

    fn render_item(&self, choice: &Choice, item_match: &FuzzyMatch, _: bool, _: &mut Window, cx: &mut App) -> AnyElement {
        let name = self.match_text(choice);
        let ranges = highlight_ranges(&name, &item_match.positions, 0);
        let is_default = matches!(choice, Choice::Application(app) if app.is_default);
        div()
            .flex()
            .flex_row()
            .items_center()
            .gap_2()
            .overflow_hidden()
            .whitespace_nowrap()
            .child(self.render_icon(choice, cx))
            .child(highlighted_text(name, ranges, cx))
            .when(is_default, |el| el.child(secondary_text(cx.theme()).child("default")))
            .into_any_element()
    }

    fn confirm(&mut self, choice: &Choice, window: &mut Window, cx: &mut App) {
        match choice {
            Choice::Application(app) => open_in_background(self.file.clone(), app.clone(), cx),
            Choice::SystemDialog => show_system_dialog(self.file.clone(), window, cx),
        }
    }
}

/// Asks which application to open `file` with, in the picker or in the
/// system's dialog, as configured. Systems without a dialog use the picker.
pub fn open_with(file: PathBuf, window: &mut Window, cx: &mut App) {
    if system::HAS_DIALOG && cx.state().config.read(cx).open_with_dialog == OpenWithDialog::Native {
        show_system_dialog(file, window, cx);
        return;
    }
    let picker = new_open_with_picker(file, window, cx);
    // Deferred, so that it works also while AppRoot itself is being updated
    window.defer(cx, move |window, cx| {
        let Some(Some(app_root)) = window.root::<AppRoot>() else {
            log::error!("The applications can't be shown: the window has no AppRoot");
            return;
        };
        app_root.update(cx, |app_root, cx| app_root.show_modal(picker, window, cx));
    });
}

fn new_open_with_picker(file: PathBuf, window: &mut Window, cx: &mut App) -> Entity<Picker<OpenWithPicker>> {
    let picker = cx.new(|cx| Picker::new(OpenWithPicker { file: file.clone(), icons: HashMap::new(), icons_loaded: false }, window, cx));
    cx.observe_release(&picker, |picker, cx| {
        for (_, image) in picker.delegate_mut().icons.drain() {
            drop_image(image, cx);
        }
    }).detach();
    let icon_side = f32::from(ICON_SIZE * window.scale_factor()).round() as u32;
    let weak_picker = picker.downgrade();
    cx.spawn(async move |cx| {
        let result = on_own_thread(move || system::applications(&file)).await;
        let apps = result.as_ref().cloned().unwrap_or_default();
        let _ = weak_picker.update(cx, |picker, cx| {
            let mut choices = Vec::new();
            match result {
                Ok(apps) => choices.extend(apps.into_iter().map(Choice::Application)),
                Err(e) => {
                    log::error!("Could not get the applications: {e}");
                    let message = format!("Could not get the applications: {e}");
                    if !system::HAS_DIALOG {
                        picker.set_error(message, cx);
                        return;
                    }
                    // The dialog can still be chosen
                    picker.set_note(Some(message.into()), cx);
                }
            }
            if system::HAS_DIALOG {
                choices.push(Choice::SystemDialog);
            }
            picker.add_items(choices, cx);
            picker.finish_loading(cx);
        });
        show_icons(weak_picker, apps, icon_side, cx).await;
    }).detach();
    picker
}

/// Adds the icons to the picker as they are loaded: the names don't wait for them.
async fn show_icons(picker: WeakEntity<Picker<OpenWithPicker>>, apps: Vec<Application>, side: u32, cx: &mut AsyncApp) {
    let (sender, receiver) = async_channel::unbounded();
    std::thread::spawn(move || {
        let result = system::load_icons(&apps, side, |app, icon| {
            // Nobody receives them once the picker is closed
            let _ = sender.send_blocking((app.id.clone(), icon));
        });
        if let Err(e) = result {
            log::warn!("Could not load the icons of the applications: {e}");
        }
    });
    while let Ok((id, icon)) = receiver.recv().await {
        let image = match render_image(icon) {
            Ok(image) => image,
            Err(e) => {
                log::warn!("Could not show the icon of {id}: {e}");
                continue;
            }
        };
        let added = picker.update(cx, |picker, cx| {
            picker.delegate_mut().icons.insert(id, image);
            cx.notify();
        });
        if added.is_err() {
            return;
        }
    }
    let _ = picker.update(cx, |picker, cx| {
        picker.delegate_mut().icons_loaded = true;
        cx.notify();
    });
}

fn open_in_background(file: PathBuf, app: Application, cx: &mut App) {
    cx.spawn(async move |cx| {
        let name = app.name.clone();
        let result = on_own_thread({
            let file = file.clone();
            move || system::open(&[file], &app)
        }).await;
        if let Err(e) = result {
            show_error(format!("Could not open {} with {name}", item_name(&file)), &file, e, cx);
        }
    }).detach();
}

fn show_system_dialog(file: PathBuf, window: &Window, cx: &mut App) {
    let parent = system::parent_window(window);
    cx.spawn(async move |cx| {
        let result = on_own_thread({
            let file = file.clone();
            move || system::show_dialog(&file, parent)
        }).await;
        if let Err(e) = result {
            show_error(format!("Could not open {}", item_name(&file)), &file, e, cx);
        }
    }).detach();
}

fn show_error(message: String, file: &Path, error: OpenWithError, cx: &mut AsyncApp) {
    log::error!("{message} ({}): {error}", file.display());
    cx.toast(Toast::error(message).details(error.to_string()));
}

/// Runs `work` on a new thread: the system's functions may block for as long as
/// a dialog is open, and on Windows they need a thread set up for them.
async fn on_own_thread<T: Send + 'static>(
    work: impl FnOnce() -> Result<T, OpenWithError> + Send + 'static,
) -> Result<T, OpenWithError> {
    let (sender, receiver) = async_channel::bounded(1);
    std::thread::spawn(move || {
        // Nobody waits for the answer when the app is closing
        let _ = sender.send_blocking(work());
    });
    receiver.recv().await.unwrap_or(Err(OpenWithError::NoAnswer))
}
