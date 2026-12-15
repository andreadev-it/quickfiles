use std::path::{Path, PathBuf};
use std::time::Duration;
use gpui::{App, AppContext, Context, Entity, EventEmitter, Subscription, Task};
use quickfiles_core::files::{LoadDirError, QuickItem};
use crate::daemon::{self, ListDirResult};

pub enum FolderContent {
    /// Not read yet: with the daemon, while waiting for its answer
    Loading,
    /// The items in the order they were read, not sorted for display
    Loaded(Vec<QuickItem>),
    Failed(LoadDirError),
}

#[derive(Clone, Copy)]
pub enum FolderEvent {
    /// The first content arrived: the panels can restore the selection and scroll they remember
    Loaded,
    /// The content was read again
    Changed,
}

/// The content of a folder on disk. It only holds data: how the items are
/// shown, sort order included, is up to the panels.
pub struct Folder {
    path: PathBuf,
    content: FolderContent,
}

impl EventEmitter<FolderEvent> for Folder {}

impl Folder {
    pub fn path(&self) -> &Path {
        &self.path
    }

    pub fn content(&self) -> &FolderContent {
        &self.content
    }

    /// The loaded items; empty while loading or after an error.
    pub fn items(&self) -> &[QuickItem] {
        match &self.content {
            FolderContent::Loaded(items) => items,
            FolderContent::Loading | FolderContent::Failed(_) => &[],
        }
    }

    pub fn error(&self) -> Option<&LoadDirError> {
        match &self.content {
            FolderContent::Failed(error) => Some(error),
            FolderContent::Loading | FolderContent::Loaded(_) => None,
        }
    }

    fn set_content(&mut self, result: ListDirResult, cx: &mut Context<Self>) {
        let event = match self.content {
            FolderContent::Loading => FolderEvent::Loaded,
            FolderContent::Loaded(_) | FolderContent::Failed(_) => FolderEvent::Changed,
        };
        self.content = match result {
            Ok(items) => FolderContent::Loaded(items),
            Err(error) => FolderContent::Failed(error),
        };
        cx.emit(event);
        cx.notify();
    }
}

/// Reads the folder at `path`: it starts as `Loading`, and emits `Loaded`
/// when the content arrives from the daemon. `is_navigation` when the user
/// went there, which counts it among the frequent folders.
pub fn load_folder(path: PathBuf, is_navigation: bool, cx: &mut App) -> Entity<Folder> {
    let folder = cx.new(|_| Folder { path, content: FolderContent::Loading });
    request_content(&folder, is_navigation, cx).detach();
    folder
}

/// Reads the folder again, keeping the current content until the new one
/// arrives; then it emits `Changed` and the task ends.
pub fn reload_folder(folder: &Entity<Folder>, cx: &mut App) -> Task<()> {
    request_content(folder, false, cx)
}

fn request_content(folder: &Entity<Folder>, is_navigation: bool, cx: &mut App) -> Task<()> {
    let path = folder.read(cx).path.clone();
    let folder = folder.downgrade();
    cx.spawn(async move |cx| {
        let result = daemon::list_dir(path, is_navigation, cx).await;
        // The folder is gone if no panel shows it anymore
        let _ = folder.update(cx, |folder, cx| folder.set_content(result, cx));
    })
}


// While the next folder loads, the previous one stays shown at most this long:
// about two frames, enough for a local answer and too short to look stuck
const MAX_STALE_TIME: Duration = Duration::from_millis(32);

pub enum ShownFolderEvent {
    /// Another folder, or none, is now shown; it may still be loading
    Replaced,
    /// The shown folder emitted this event
    Folder(FolderEvent),
}

/// A panel showing a folder through a `ShownFolder`.
pub trait FolderPanel: Sized + 'static {
    fn shown_folder(&mut self) -> &mut ShownFolder;
    fn on_shown_folder_event(&mut self, event: ShownFolderEvent, cx: &mut Context<Self>);
}

/// The folder a panel shows. When it is replaced, the previous one stays shown
/// until the new one is loaded, for `MAX_STALE_TIME` at most, so that a fast
/// answer doesn't leave an empty frame.
#[derive(Default)]
pub struct ShownFolder {
    shown: Option<(Entity<Folder>, Subscription)>,
    incoming: Option<(Entity<Folder>, Subscription, Task<()>)>,
}

impl ShownFolder {
    pub fn folder(&self) -> Option<&Entity<Folder>> {
        self.shown.as_ref().map(|(folder, _)| folder)
    }

    /// Shows the folder at `path` in `panel`, or none at once.
    /// `is_navigation` when the user went there (see `load_folder`).
    pub fn show<T: FolderPanel>(panel: &mut T, path: Option<PathBuf>, is_navigation: bool, cx: &mut Context<T>) {
        let this = panel.shown_folder();
        let Some(path) = path else {
            this.incoming = None;
            if this.shown.take().is_some() {
                panel.on_shown_folder_event(ShownFolderEvent::Replaced, cx);
            }
            return;
        };
        if this.folder().is_some_and(|folder| folder.read(cx).path() == path) {
            this.incoming = None;
            return;
        }
        if this.incoming.as_ref().is_some_and(|(folder, _, _)| folder.read(cx).path() == path) {
            return;
        }

        let folder = load_folder(path, is_navigation, cx);
        let subscription = cx.subscribe(&folder, Self::on_folder_event::<T>);
        let deadline = cx.spawn(async move |panel, cx| {
            cx.background_executor().timer(MAX_STALE_TIME).await;
            let _ = panel.update(cx, Self::show_incoming);
        });
        // Replacing an incoming folder drops it with its deadline
        panel.shown_folder().incoming = Some((folder, subscription, deadline));
    }

    fn on_folder_event<T: FolderPanel>(panel: &mut T, folder: Entity<Folder>, event: &FolderEvent, cx: &mut Context<T>) {
        let is_incoming = panel.shown_folder().incoming.as_ref().is_some_and(|(incoming, _, _)| *incoming == folder);
        if is_incoming {
            Self::show_incoming(panel, cx);
        } else {
            panel.on_shown_folder_event(ShownFolderEvent::Folder(*event), cx);
        }
    }

    fn show_incoming<T: FolderPanel>(panel: &mut T, cx: &mut Context<T>) {
        let this = panel.shown_folder();
        if let Some((folder, subscription, _)) = this.incoming.take() {
            this.shown = Some((folder, subscription));
            panel.on_shown_folder_event(ShownFolderEvent::Replaced, cx);
        }
    }
}
