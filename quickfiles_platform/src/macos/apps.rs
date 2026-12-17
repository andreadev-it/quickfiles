//! The applications LaunchServices knows, through `NSWorkspace`. macOS has no
//! dialog to choose one: Finder's "Open With" is a menu of its own.

use std::collections::HashSet;
use std::path::Path;
use std::sync::mpsc;
use std::time::Duration;
use block2::RcBlock;
use image::ImageFormat;
use objc2::rc::{Retained, autoreleasepool};
use objc2::runtime::NSObjectProtocol;
use objc2::{AllocAnyThread, sel};
use objc2_app_kit::{NSBitmapImageFileType, NSBitmapImageRep, NSRunningApplication, NSWorkspace, NSWorkspaceOpenConfiguration};
use objc2_foundation::{NSArray, NSDictionary, NSError, NSFileManager, NSPoint, NSRect, NSSize, NSString, NSURL};
use objc2_uniform_type_identifiers::UTTypeData;
use quickfiles_core::files::Thumbnail;
use raw_window_handle::RawWindowHandle;
use crate::apps::{Application, AppsError};
use crate::images::fit;

/// The dialog it would belong to doesn't exist
pub struct ParentWindow;

pub const HAS_DIALOG: bool = false;

/// How long to wait for macOS to say whether the application could open the
/// file: one that starts slowly is not an error.
const OPEN_TIMEOUT: Duration = Duration::from_secs(30);

/// The ids are the paths of the applications: two copies of one, like two
/// versions, have the same bundle id.
pub fn applications(file: &Path) -> Result<Vec<Application>, AppsError> {
    autoreleasepool(|_| {
        let workspace = NSWorkspace::sharedWorkspace();
        if !workspace.respondsToSelector(sel!(URLsForApplicationsToOpenURL:)) {
            return Err(AppsError::System("this needs macOS 12 or later".to_string()));
        }
        let url = file_url(file);
        let default = workspace.URLForApplicationToOpenURL(&url).and_then(|app| path_of(&app));
        let mut urls = workspace.URLsForApplicationsToOpenURL(&url);
        if urls.is_empty() {
            // SAFETY: a constant of the system
            urls = workspace.URLsForApplicationsToOpenContentType(unsafe { UTTypeData });
        }
        let mut seen = HashSet::new();
        Ok(urls.iter()
            .filter_map(|app| path_of(&app))
            .filter(|path| seen.insert(path.clone()))
            .map(|path| Application { is_default: default.as_deref() == Some(path.as_str()), name: display_name(&path), icon: None, id: path })
            .collect())
    })
}

pub fn icon_loader(side: u32) -> Result<impl Fn(&Application) -> Option<Thumbnail>, AppsError> {
    let workspace = NSWorkspace::sharedWorkspace();
    Ok(move |app: &Application| autoreleasepool(|_| icon(&workspace, &app.id, side)))
}

/// The icon of the application, drawn at the size closest to `side`.
fn icon(workspace: &NSWorkspace, path: &str, side: u32) -> Option<Thumbnail> {
    let image = workspace.iconForFile(&NSString::from_str(path));
    let mut rect = NSRect::new(NSPoint::new(0.0, 0.0), NSSize::new(f64::from(side), f64::from(side)));
    // SAFETY: the rectangle lives through the call, and no hints are given
    let pixels = unsafe { image.CGImageForProposedRect_context_hints(&mut rect, None, None) }?;
    let bitmap = NSBitmapImageRep::initWithCGImage(NSBitmapImageRep::alloc(), &pixels);
    // SAFETY: an empty dictionary is valid properties
    let png = unsafe { bitmap.representationUsingType_properties(NSBitmapImageFileType::PNG, &NSDictionary::new()) }?;
    let image = image::load_from_memory_with_format(&png.to_vec(), ImageFormat::Png).ok()?.into_rgba8();
    Some(fit(image, side))
}

pub fn open(file: &Path, app: &Application) -> Result<(), AppsError> {
    if !Path::new(&app.id).exists() {
        return Err(AppsError::NotFound(app.name.clone()));
    }
    autoreleasepool(|_| {
        let app_url = NSURL::fileURLWithPath(&NSString::from_str(&app.id));
        let (sender, receiver) = mpsc::sync_channel(1);
        let handler = RcBlock::new(move |_: *mut NSRunningApplication, error: *mut NSError| {
            // SAFETY: macOS passes a valid error, or null when there is none
            let message = unsafe { error.as_ref() }.map(|error| error.localizedDescription().to_string());
            let _ = sender.send(message);
        });
        NSWorkspace::sharedWorkspace().openURLs_withApplicationAtURL_configuration_completionHandler(
            &NSArray::from_retained_slice(&[file_url(file)]),
            &app_url,
            &NSWorkspaceOpenConfiguration::configuration(),
            Some(&handler),
        );
        match receiver.recv_timeout(OPEN_TIMEOUT) {
            Ok(Some(message)) => Err(AppsError::System(message)),
            _ => Ok(()),
        }
    })
}

pub fn show_dialog(_: &Path, _: ParentWindow) -> Result<(), AppsError> {
    Err(AppsError::NoDialog)
}

pub fn parent_window(_: Option<RawWindowHandle>) -> ParentWindow {
    ParentWindow
}

fn file_url(path: &Path) -> Retained<NSURL> {
    NSURL::fileURLWithPath(&NSString::from_str(&path.to_string_lossy()))
}

fn path_of(url: &NSURL) -> Option<String> {
    url.path().map(|path| path.to_string())
}

/// The name Finder shows, in the user's language and without ".app".
fn display_name(path: &str) -> String {
    let name = NSFileManager::defaultManager().displayNameAtPath(&NSString::from_str(path)).to_string();
    name.strip_suffix(".app").map(str::to_string).unwrap_or(name)
}
