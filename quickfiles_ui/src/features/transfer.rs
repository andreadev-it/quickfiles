use std::path::PathBuf;
use std::rc::Rc;
use gpui::{App, AsyncApp, ExternalPaths, FileDragPaths, InteractiveElement, Styled, Window};
use crate::colors;
use crate::daemon;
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
        .drag_over::<FileDragPaths>(|style, _, _, _| style.bg(colors::BACKGROUND_ACTIVE))
        .drag_over::<ExternalPaths>(|style, _, _, _| style.bg(colors::BACKGROUND_ACTIVE))
        .on_drop(move |paths: &FileDragPaths, window, cx| {
            let paths: Vec<PathBuf> = paths.entries().iter().map(|(path, _)| path.clone()).collect();
            on_drop(&paths, window, cx);
        })
        .on_drop(move |paths: &ExternalPaths, window, cx| on_external_drop(paths.paths(), window, cx))
}

/// Asks the daemon to move or copy `paths` into `destination`, skipping the
/// ones already there. Moved items leave the clipboard.
pub async fn transfer_into(destination: PathBuf, paths: Vec<PathBuf>, operation: ClipboardOperation, cx: &mut AsyncApp) {
    // A root has no name: it can't be put inside another folder
    let transfers: Vec<(PathBuf, PathBuf)> = paths.into_iter()
        .filter(|from| from.parent() != Some(destination.as_path()))
        .filter_map(|from| Some((destination.join(from.file_name()?), from)))
        .collect();
    for (to, from) in transfers {
        let result = match operation {
            ClipboardOperation::Cut => daemon::move_item(from.clone(), to, false, cx).await,
            ClipboardOperation::Copy => daemon::copy(from.clone(), to, false, cx).await,
        };
        match result {
            Ok(()) if operation == ClipboardOperation::Cut => {
                cx.update(|cx| cx.update_state(|state, cx| state.remove_from_clipboard(&from, cx)));
            }
            Ok(()) => {}
            Err(e) => log::error!("Could not put {} in {}: {e}", from.display(), destination.display()),
        }
    }
}
