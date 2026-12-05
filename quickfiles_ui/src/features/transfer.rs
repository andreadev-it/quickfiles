use std::path::PathBuf;
use std::rc::Rc;
use gpui::{App, AsyncApp, ExternalPaths, FileDragPaths, InteractiveElement, Styled, Window};
use crate::structs::ThemeExtension;
use quickfiles_core::protocol::FileOp;
use crate::daemon;
use crate::features::toasts::{ToastExtension, failures_toast, item_name};
use crate::structs::{ClipboardOperation, StateExtension};

/// Items dropped in a panel, to be put into `destination`.
#[derive(Clone)]
pub struct ItemsDropped {
    pub paths: Vec<PathBuf>,
    pub destination: PathBuf,
    pub operation: ClipboardOperation,
}

impl ItemsDropped {
    /// Moves the items while Shift is held, copies them otherwise.
    pub fn new(paths: Vec<PathBuf>, destination: PathBuf, window: &Window) -> Self {
        let operation = if window.modifiers().shift { ClipboardOperation::Cut } else { ClipboardOperation::Copy };
        Self { paths, destination, operation }
    }
}

/// Lets `panel` receive the items dragged from quickfiles or from the system.
pub fn receive_drops<E: InteractiveElement + Styled>(panel: E, on_drop: impl Fn(&[PathBuf], &mut Window, &mut App) + 'static) -> E {
    let on_drop = Rc::new(on_drop);
    let on_external_drop = on_drop.clone();
    panel
        .drag_over::<FileDragPaths>(|style, _, _, cx| style.bg(cx.theme().hover_background))
        .drag_over::<ExternalPaths>(|style, _, _, cx| style.bg(cx.theme().hover_background))
        .on_drop(move |paths: &FileDragPaths, window, cx| {
            let paths: Vec<PathBuf> = paths.entries().iter().map(|(path, _)| path.clone()).collect();
            on_drop(&paths, window, cx);
        })
        .on_drop(move |paths: &ExternalPaths, window, cx| on_external_drop(paths.paths(), window, cx))
}

/// Asks the daemon to move or copy `paths` into `destination`, skipping the
/// ones already there: it does them all even if the app closes meanwhile. Moved items leave the clipboard, and the ones that
/// can't be put there are shown in a single toast.
pub async fn transfer_into(destination: PathBuf, paths: Vec<PathBuf>, operation: ClipboardOperation, cx: &mut AsyncApp) {
    // A root has no name: it can't be put inside another folder
    let transfers: Vec<(PathBuf, PathBuf)> = paths.into_iter()
        .filter(|from| from.parent() != Some(destination.as_path()))
        .filter_map(|from| Some((destination.join(from.file_name()?), from)))
        .collect();
    let total = transfers.len();
    let ops = transfers.iter()
        .map(|(to, from)| {
            let (from, to) = (from.clone(), to.clone());
            match operation {
                ClipboardOperation::Cut => FileOp::Move { from, to, overwrite: false },
                ClipboardOperation::Copy => FileOp::Copy { from, to, overwrite: false },
            }
        })
        .collect();
    let mut results = cx.update(|cx| daemon::file_ops(ops, cx));
    let mut failures = Vec::new();
    for (_, from) in transfers {
        let Some(result) = results.next().await else { break };
        match result {
            Ok(()) if operation == ClipboardOperation::Cut => {
                cx.update(|cx| cx.update_state(|state, cx| state.remove_from_clipboard(&from, cx)));
            }
            Ok(()) => {}
            Err(e) => {
                log::error!("Could not put {} in {}: {e}", from.display(), destination.display());
                failures.push((item_name(&from), e.to_string()));
            }
        }
    }
    let folder = item_name(&destination);
    if let Some(toast) = failures_toast(&failures, total, |items| format!("Could not put {items} in {folder}")) {
        cx.toast(toast);
    }
}
