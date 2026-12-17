//! "Open with" (`O`): a picker of the applications that open the current
//! file. The one used last for its extension comes first, then the default one.
//! If the configuration asks for it, the system's own dialog opens instead.
//!
//! The functions of `quickfiles_platform::apps` block, so they run on threads
//! of their own.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use gpui::{AnyElement, App, AppContext, AsyncApp, Entity, ParentElement, Pixels, RenderImage, SharedString, Styled, WeakEntity, Window, div, img, prelude::*, px};
use quickfiles_core::config::OpenWithDialog;
use quickfiles_platform::apps::{self, Application, AppsError, ParentWindow};
use crate::components::{AppRoot, OrderStrategy, Picker, PickerDelegate, highlighted_text, icon, secondary_text};
use crate::features::fuzzy::{FuzzyMatch, highlight_ranges};
use crate::features::images::{drop_image, render_image};
use crate::features::recent::RecentList;
use crate::features::toasts::{ToastExtension, item_name};
use crate::structs::{StateExtension, ThemeExtension, Toast};

/// A little larger than the other icons: those of the applications have more details
const ICON_SIZE: Pixels = px(16.0);

/// The applications used, each with the extension of the file (see `usage`)
const RECENT_APPS: RecentList = RecentList::new("recent_apps", 200);

pub enum Choice {
    Application {
        app: Application,
        /// The one chosen last for a file with the same extension
        is_last_used: bool,
    },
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
            Choice::Application { app, .. } => match self.icons.get(&app.id) {
                Some(image) => frame.child(img(image.clone()).size(ICON_SIZE)),
                None => frame.when(self.icons_loaded, |el| el.child(icon("cube").color(muted))),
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
            Choice::Application { app, .. } => app.name.clone(),
            Choice::SystemDialog => "Other...".to_string(),
        }
    }

    fn order_strategy(&self) -> OrderStrategy {
        OrderStrategy::PreserveWhenUnfiltered
    }

    fn render_item(&self, choice: &Choice, item_match: &FuzzyMatch, _: bool, _: &mut Window, cx: &mut App) -> AnyElement {
        let name = self.match_text(choice);
        let ranges = highlight_ranges(&name, &item_match.positions, 0);
        let tag = match choice {
            Choice::Application { app, .. } if app.is_default => Some("default"),
            Choice::Application { is_last_used: true, .. } => Some("last used"),
            _ => None,
        };
        div()
            .flex()
            .flex_row()
            .items_center()
            .gap_2()
            .overflow_hidden()
            .whitespace_nowrap()
            .child(self.render_icon(choice, cx))
            .child(highlighted_text(name, ranges, cx))
            .children(tag.map(|tag| secondary_text(cx.theme()).child(tag)))
            .into_any_element()
    }

    fn confirm(&mut self, choice: &Choice, window: &mut Window, cx: &mut App) {
        match choice {
            Choice::Application { app, .. } => open_in_background(self.file.clone(), app.clone(), cx),
            Choice::SystemDialog => show_system_dialog(self.file.clone(), window, cx),
        }
    }
}

/// Asks which application to open `file` with, in the picker or in the
/// system's dialog, as configured. Without a dialog, it is the picker.
pub fn open_with(file: PathBuf, window: &mut Window, cx: &mut App) {
    if cx.state().config.read(cx).open_with_dialog == OpenWithDialog::Default {
        show_picker(file, window, cx);
        return;
    }
    let closed = system_dialog(file.clone(), window);
    window.spawn(cx, async move |cx| match closed.await {
        Ok(()) => {}
        Err(AppsError::NoDialog) => {
            let _ = cx.update(|window, cx| show_picker(file, window, cx));
        }
        Err(e) => show_error(format!("Could not open {}", item_name(&file)), &file, e, cx),
    }).detach();
}

fn show_picker(file: PathBuf, window: &mut Window, cx: &mut App) {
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
        let result = on_own_thread(move || {
            let mut apps = apps::applications(&file)?;
            let ids: Vec<&str> = apps.iter().map(|app| app.id.as_str()).collect();
            let last_used = last_used(&RECENT_APPS.load(), &file, &ids);
            if let Some(index) = last_used {
                // Before the others, which stay in their order
                apps[..=index].rotate_right(1);
            }
            Ok((apps, last_used.is_some()))
        }).await;
        let shown = weak_picker.update(cx, |picker, cx| {
            if let Err(e) = &result {
                let message = format!("Could not get the applications: {e}");
                log::error!("{message}");
                if !apps::HAS_DIALOG {
                    picker.set_error(message, cx);
                    return;
                }
                // The dialog can still be chosen
                picker.set_note(Some(message.into()), cx);
            }
            let mut choices = Vec::new();
            if let Ok((apps, has_last_used)) = &result {
                choices.extend(apps.iter().enumerate().map(|(index, app)| {
                    Choice::Application { app: app.clone(), is_last_used: *has_last_used && index == 0 }
                }));
            }
            choices.extend(apps::HAS_DIALOG.then_some(Choice::SystemDialog));
            picker.add_items(choices, cx);
            picker.finish_loading(cx);
        });
        if let (Ok(()), Ok((apps, _))) = (shown, result) {
            show_icons(weak_picker, apps, icon_side, cx).await;
        }
    }).detach();
    picker
}

/// Adds the icons to the picker as they are loaded: the names don't wait for them.
async fn show_icons(picker: WeakEntity<Picker<OpenWithPicker>>, apps: Vec<Application>, side: u32, cx: &mut AsyncApp) {
    let (sender, receiver) = async_channel::unbounded();
    std::thread::spawn(move || {
        let result = apps::load_icons(&apps, side, |app, icon| {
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
            move || {
                apps::open(&file, &app)?;
                RECENT_APPS.add(&usage(&file, &app.id));
                Ok(())
            }
        }).await;
        if let Err(e) = result {
            show_error(format!("Could not open {} with {name}", item_name(&file)), &file, e, cx);
        }
    }).detach();
}

/// Tells the use of an application for a type of file in the recent ones, like
/// "png: org.gimp.GIMP". The files without an extension count as a type.
fn usage(file: &Path, app_id: &str) -> String {
    let extension = file.extension().unwrap_or_default().to_string_lossy().to_lowercase();
    format!("{extension}: {app_id}")
}

/// The place in `app_ids` of the application used last for the extension of
/// `file`: one no longer there gives its place to the one used before it.
fn last_used(recent: &[String], file: &Path, app_ids: &[&str]) -> Option<usize> {
    recent.iter().find_map(|used| app_ids.iter().position(|id| *used == usage(file, id)))
}

fn show_system_dialog(file: PathBuf, window: &Window, cx: &mut App) {
    let closed = system_dialog(file.clone(), window);
    cx.spawn(async move |cx| {
        if let Err(e) = closed.await {
            show_error(format!("Could not open {}", item_name(&file)), &file, e, cx);
        }
    }).detach();
}

/// Opens the system's dialog at once. The answer arrives when it's closed.
fn system_dialog(file: PathBuf, window: &Window) -> impl Future<Output = Result<(), AppsError>> + use<> {
    let parent = ParentWindow::new(window);
    on_own_thread(move || apps::show_dialog(&file, parent))
}

fn show_error(message: String, file: &Path, error: AppsError, cx: &mut AsyncApp) {
    log::error!("{message} ({}): {error}", file.display());
    cx.toast(Toast::error(message).details(error.to_string()));
}

/// Starts `work` on a new thread at once, to be awaited when its answer is needed.
fn on_own_thread<T: Send + 'static>(
    work: impl FnOnce() -> Result<T, AppsError> + Send + 'static,
) -> impl Future<Output = Result<T, AppsError>> {
    let (sender, receiver) = async_channel::bounded(1);
    std::thread::spawn(move || {
        // Nobody waits for the answer when the app is closing
        let _ = sender.send_blocking(work());
    });
    async move { receiver.recv().await.unwrap_or(Err(AppsError::System("the system did not answer".to_string()))) }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_use_of_an_application_counts_for_the_extension() {
        let usage = |file: &str| usage(Path::new(file), "app");
        assert_eq!(usage("/a/photo.png"), "png: app");
        assert_eq!(usage("/b/Other.PNG"), usage("/a/photo.png"));
        assert_ne!(usage("/a/photo.jpg"), usage("/a/photo.png"));
        assert_eq!(usage("/a.b/Makefile"), usage("/a/README"));
    }

    #[test]
    fn the_application_used_last_is_one_still_there() {
        let recent = ["txt: editor", "png: gone", "png: paint", "png: viewer"].map(str::to_string);
        let last_used = |file: &str, app_ids: &[&str]| last_used(&recent, Path::new(file), app_ids);
        assert_eq!(last_used("a.png", &["viewer", "editor", "paint"]), Some(2));
        assert_eq!(last_used("a.txt", &["viewer", "editor"]), Some(1));
        assert_eq!(last_used("a.jpg", &["viewer", "editor", "paint"]), None);
    }
}
