//! What the tests of the views need: the app's state, and folders that only
//! exist in memory.

use std::path::{Path, PathBuf};
use std::rc::Rc;
use gpui::{AppContext, TestAppContext};
use quickfiles_core::config::Config;
use quickfiles_core::files::{ItemType, LoadDirError, QuickItem};
use quickfiles_core::protocol::{Request, Response};
use crate::{daemon, input};
use crate::structs::{AppState, Markers, TabData, Theme};

/// A folder and the names of the files in it.
pub type FakeFolder = (&'static str, &'static [&'static str]);

/// Sets up the app with a tab on the first of `folders`, the only ones that
/// can be read. No file of the user is touched.
pub fn init_app(folders: &'static [FakeFolder], cx: &mut TestAppContext) {
    cx.update(|cx| {
        daemon::init_fake(Rc::new(|request| answer(folders, request)), cx);
        input::init_without_keys(cx);
        cx.set_global(Theme::default());
        let config = Config::default();
        let tab = cx.new(|_| TabData::new(PathBuf::from(folders[0].0), config.sort));
        let state = AppState {
            curtab: cx.new(|cx| tab.read_with(cx, |tab, _| tab.id())),
            tabs: vec![tab],
            markers: cx.new(|_| Markers::default()),
            devices: cx.new(|_| Vec::new()),
            sidebar_visible: cx.new(|_| false),
            relative_numbers: cx.new(|_| false),
            show_hidden: cx.new(|_| false),
            show_size: cx.new(|_| false),
            show_date: cx.new(|_| false),
            clipboard: cx.new(|_| None),
            config: cx.new(|_| config),
        };
        cx.set_global(state);
    });
}

fn answer(folders: &[FakeFolder], request: Request) -> Option<Response> {
    let Request::ListDir { id, path, .. } = request else { return None };
    let result = folders.iter()
        .find(|(folder, _)| Path::new(folder) == path)
        .map(|(_, names)| names.iter().map(|name| file(path.join(name))).collect())
        .ok_or(LoadDirError::NotFound);
    Some(Response::ListDir { id, result })
}

fn file(path: PathBuf) -> QuickItem {
    QuickItem { path, item_type: ItemType::File, size: 0, modified: None, created: None, hidden: false }
}
