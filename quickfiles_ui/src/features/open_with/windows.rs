//! The applications registered in the Windows Shell, and its "Open with" dialog.

use std::path::{Path, PathBuf};
use gpui::Window;
use quickfiles_core::files::Thumbnail;
use quickfiles_core::shell_image::{ShellImage, shell_image};
use raw_window_handle::{HasWindowHandle, RawWindowHandle};
use windows::Win32::Foundation::{ERROR_CANCELLED, HWND};
use windows::Win32::System::Com::{COINIT_APARTMENTTHREADED, CoInitializeEx, CoTaskMemFree, CoUninitialize, IDataObject};
use windows::Win32::UI::Shell::{ASSOC_FILTER_NONE, ASSOCF_INIT_IGNOREUNKNOWN, ASSOCSTR, ASSOCSTR_EXECUTABLE, ASSOCSTR_FRIENDLYAPPNAME, AssocQueryStringW, BHID_DataObject, IAssocHandler, IShellItem, OAIF_EXEC, OPENASINFO, SHAssocEnumHandlers, SHCreateItemFromParsingName, SHLoadIndirectString, SHOpenWithDialog};
use windows::core::{HSTRING, PCWSTR, PWSTR};
use super::{Application, OpenWithError};

pub const HAS_DIALOG: bool = true;

/// The applications recommended for the type of `file`, the default one first.
/// For a type without any, all those Windows would offer for any file, by name.
pub fn applications(file: &Path) -> Result<Vec<Application>, OpenWithError> {
    let _com = Com::init()?;
    let extension = extension(file);
    let default = DefaultApplication::of(&extension);
    let (mut recommended, mut others) = (Vec::new(), Vec::new());
    for handler in handlers(&extension)? {
        let Some((id, name)) = identify(&handler) else { continue };
        let app = Application { is_default: default.is(&id, &name), icon: icon_location(&handler), id, name };
        // SAFETY: the handler is valid
        let is_recommended = unsafe { handler.IsRecommended() }.0 == 0;
        if is_recommended { recommended.push(app) } else { others.push(app) }
    }
    if recommended.is_empty() {
        others.sort_by_key(|app| app.name.to_lowercase());
        return Ok(others);
    }
    // Stable: the others stay in the order of Windows
    recommended.sort_by_key(|app| !app.is_default);
    Ok(recommended)
}

/// Passes to `on_icon` the icon of each application that has one, to fit in a
/// square of `side` pixels.
pub fn load_icons(apps: &[Application], side: u32, mut on_icon: impl FnMut(&Application, Thumbnail)) -> Result<(), OpenWithError> {
    let _com = Com::init()?;
    for app in apps {
        match load_icon(app, side) {
            Some(icon) => on_icon(app, icon),
            None => log::debug!("No icon for {}", app.name),
        }
    }
    Ok(())
}

/// A Store app has an image in its package, the others have the icon of their program.
fn load_icon(app: &Application, side: u32) -> Option<Thumbnail> {
    let package_image = app.icon.as_deref()
        .filter(|icon| icon.starts_with('@'))
        .and_then(package_file)
        // Larger than needed, for what remains without its margins
        .and_then(|path| shell_image(Path::new(&path), side * 3, ShellImage::Thumbnail).ok())
        .map(without_margins);
    package_image.or_else(|| {
        let program = Some(app.id.as_str()).filter(|id| Path::new(id).is_absolute()).or(app.icon.as_deref())?;
        shell_image(Path::new(program), side, ShellImage::Icon).ok()
    })
}

/// The smallest square, in the middle of the image, that holds all that is
/// visible: the images of the Store apps have wide transparent margins, which
/// would make them look smaller than the other icons.
fn without_margins(image: Thumbnail) -> Thumbnail {
    let (width, height) = (image.width as usize, image.height as usize);
    let pixels = image.rgba.as_chunks::<4>().0;
    let margin = pixels.iter()
        .enumerate()
        .filter(|(_, pixel)| pixel[3] != 0)
        .map(|(index, _)| {
            let (x, y) = (index % width, index / width);
            x.min(y).min(width - 1 - x).min(height - 1 - y)
        })
        .min()
        .unwrap_or(0);
    if margin == 0 || width != height {
        return image;
    }
    let side = width - 2 * margin;
    let rgba = pixels.chunks_exact(width)
        .skip(margin)
        .take(side)
        .flat_map(|row| row[margin..margin + side].as_flattened())
        .copied()
        .collect();
    Thumbnail { width: side as u32, height: side as u32, rgba }
}

/// The file a location like "@{package?ms-resource://...}" stands for.
fn package_file(location: &str) -> Option<String> {
    let mut buffer = [0u16; 1024];
    // SAFETY: the location is a valid string, and the buffer carries its own size
    unsafe { SHLoadIndirectString(&HSTRING::from(location), &mut buffer, None) }.ok()?;
    Some(until_nul(&buffer))
}

fn icon_location(handler: &IAssocHandler) -> Option<String> {
    let mut location = PWSTR::null();
    let mut index = 0;
    // SAFETY: both are written, and the string is ours to free
    unsafe {
        handler.GetIconLocation(&mut location, &mut index).ok()?;
        (!location.is_null()).then(|| take_string(location))
    }
}

/// Opens `files`, all of the type `app` was listed for.
pub fn open(files: &[PathBuf], app: &Application) -> Result<(), OpenWithError> {
    let _com = Com::init()?;
    for file in files {
        // The handlers can't leave the thread that listed them: it is looked for again
        let handler = handlers(&extension(file))?
            .into_iter()
            .find(|handler| identify(handler).is_some_and(|(id, name)| id == app.id && name == app.name))
            .ok_or_else(|| OpenWithError::AppNotFound(app.name.clone()))?;
        // SAFETY: the path is a valid string, and no bind context is needed
        unsafe {
            let item: IShellItem = SHCreateItemFromParsingName(&HSTRING::from(file.as_os_str()), None)?;
            let data: IDataObject = item.BindToHandler(None, &BHID_DataObject)?;
            handler.Invoke(&data)?;
        }
    }
    Ok(())
}

/// The handle of the window the dialog belongs to, as a number that can go to another thread.
pub fn parent_window(window: &Window) -> Option<isize> {
    match HasWindowHandle::window_handle(window).ok()?.as_raw() {
        RawWindowHandle::Win32(handle) => Some(handle.hwnd.get()),
        _ => None,
    }
}

/// Lets the user choose in the system's dialog, which then opens the file.
/// It returns when the dialog is closed.
pub fn show_dialog(file: &Path, parent: Option<isize>) -> Result<(), OpenWithError> {
    let _com = Com::init()?;
    let file = HSTRING::from(file.as_os_str());
    let info = OPENASINFO { pcszFile: PCWSTR(file.as_ptr()), pcszClass: PCWSTR::null(), oaifInFlags: OAIF_EXEC };
    // SAFETY: `file` lives until the dialog is closed
    match unsafe { SHOpenWithDialog(parent.map(|hwnd| HWND(hwnd as _)), &info) } {
        Err(e) if e.code() == ERROR_CANCELLED.to_hresult() => Ok(()),
        result => Ok(result?),
    }
}

/// What Windows tells the type of a file by: the name from its last dot on,
/// even when it starts with it, or nothing without a dot.
fn extension(file: &Path) -> HSTRING {
    let name = file.file_name().unwrap_or_default().to_string_lossy();
    HSTRING::from(name.rfind('.').map_or("", |dot| &name[dot..]))
}

/// The handlers for `extension`, those recommended first, then the generic ones.
fn handlers(extension: &HSTRING) -> Result<Vec<IAssocHandler>, OpenWithError> {
    let mut handlers = Vec::new();
    // SAFETY: the extension is a valid string, and `Next` fills the slice it is given
    unsafe {
        let list = SHAssocEnumHandlers(extension, ASSOC_FILTER_NONE)?;
        loop {
            let mut next = [None];
            list.Next(&mut next, None)?;
            let [Some(handler)] = next else { break };
            handlers.push(handler);
        }
    }
    Ok(handlers)
}

/// The handler's id, the path of its program unless it is a Store app, and the
/// name to show. `None` for those left behind by an application uninstalled.
fn identify(handler: &IAssocHandler) -> Option<(String, String)> {
    // SAFETY: both strings are ours to free, which `take_string` does
    let (id, name) = unsafe { (take_string(handler.GetName().ok()?), take_string(handler.GetUIName().ok()?)) };
    let program = Path::new(&id);
    if program.is_absolute() && matches!(program.try_exists(), Ok(false)) {
        return None;
    }
    let name = display_name(name);
    (!name.is_empty()).then_some((id, name))
}

/// Windows gives the whole path of a program that doesn't say its name.
fn display_name(name: String) -> String {
    let path = Path::new(&name);
    if !path.is_absolute() {
        return name;
    }
    path.file_stem().map(|stem| stem.to_string_lossy().into_owned()).unwrap_or(name)
}

/// # Safety
/// `text` must be a string allocated by COM, used no more by the caller.
unsafe fn take_string(text: PWSTR) -> String {
    // SAFETY: as above
    unsafe {
        let copy = String::from_utf16_lossy(text.as_wide());
        CoTaskMemFree(Some(text.0.cast()));
        copy
    }
}

/// The application a type of file is opened with, as far as Windows tells:
/// a Store app may have a name only.
struct DefaultApplication {
    program: Option<String>,
    name: Option<String>,
}

impl DefaultApplication {
    fn of(extension: &HSTRING) -> Self {
        Self {
            program: association(extension, ASSOCSTR_EXECUTABLE),
            name: association(extension, ASSOCSTR_FRIENDLYAPPNAME),
        }
    }

    fn is(&self, id: &str, name: &str) -> bool {
        match &self.program {
            Some(program) => program.eq_ignore_ascii_case(id),
            None => self.name.as_deref() == Some(name),
        }
    }
}

fn association(extension: &HSTRING, what: ASSOCSTR) -> Option<String> {
    if extension.is_empty() {
        return None;
    }
    let mut length = 0;
    // SAFETY: without a buffer, only the length needed is written
    let _ = unsafe { AssocQueryStringW(ASSOCF_INIT_IGNOREUNKNOWN, what, extension, None, None, &mut length) };
    if length == 0 {
        return None;
    }
    let mut buffer = vec![0u16; length as usize];
    // SAFETY: `length` is the size of the buffer
    unsafe { AssocQueryStringW(ASSOCF_INIT_IGNOREUNKNOWN, what, extension, None, Some(PWSTR(buffer.as_mut_ptr())), &mut length) }
        .ok()
        .ok()?;
    Some(until_nul(&buffer))
}

fn until_nul(buffer: &[u16]) -> String {
    let end = buffer.iter().position(|unit| *unit == 0).unwrap_or(buffer.len());
    String::from_utf16_lossy(&buffer[..end])
}

/// Keeps COM initialized on this thread while the Shell is used. The Shell
/// wants an apartment of its own, so never on a thread of GPUI.
struct Com;

impl Com {
    fn init() -> Result<Self, OpenWithError> {
        // SAFETY: matched by CoUninitialize when dropped
        unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED) }.ok()?;
        Ok(Self)
    }
}

impl Drop for Com {
    fn drop(&mut self) {
        // SAFETY: COM was initialized by `init`
        unsafe { CoUninitialize() };
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_type_is_the_name_from_the_last_dot() {
        assert_eq!(extension(Path::new(r"C:\a.b\photo.old.PNG")), ".PNG");
        assert_eq!(extension(Path::new(r"C:\a.b\.gitignore")), ".gitignore");
        assert_eq!(extension(Path::new(r"C:\a.b\Makefile")), "");
    }

    #[test]
    fn a_path_is_shown_as_the_name_of_its_program() {
        assert_eq!(display_name(r"C:\Program Files\Some App\some-app.exe".to_string()), "some-app");
        assert_eq!(display_name("Paint 3D".to_string()), "Paint 3D");
    }

    #[test]
    fn a_default_with_a_program_is_told_by_it() {
        let default = DefaultApplication { program: Some(r"C:\App\app.exe".to_string()), name: Some("App".to_string()) };
        assert!(default.is(r"c:\app\App.exe", "Another name"));
        assert!(!default.is(r"C:\Other\app.exe", "App"));
        let store_app = DefaultApplication { program: None, name: Some("Photos".to_string()) };
        assert!(store_app.is("Photos", "Photos"));
        assert!(!DefaultApplication { program: None, name: None }.is("Photos", "Photos"));
    }

    #[test]
    fn the_margins_go_away_the_same_on_every_side() {
        let opaque = [9, 9, 9, 255];
        let image = |side: usize, visible: &[usize]| Thumbnail {
            width: side as u32,
            height: side as u32,
            rgba: (0..side * side).flat_map(|index| if visible.contains(&index) { opaque } else { [0; 4] }).collect(),
        };
        // One pixel off the center of a 5x5: the square around the center that holds it
        assert_eq!(without_margins(image(5, &[12, 13])), image(3, &[4, 5]));
        // Up to the edge, or with nothing to see, it stays as it is
        assert_eq!(without_margins(image(3, &[3])), image(3, &[3]));
        assert_eq!(without_margins(image(3, &[])), image(3, &[]));
    }

    // Every Windows has an application for any file, like Notepad
    #[test]
    fn an_unknown_type_still_has_applications() {
        let apps = applications(Path::new(r"C:\file.quickfiles-unknown-type")).unwrap();
        assert!(!apps.is_empty());
        assert!(apps.iter().all(|app| !app.is_default));
    }
}
