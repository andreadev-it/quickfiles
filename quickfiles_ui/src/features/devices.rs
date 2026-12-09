use std::path::Path;
use gpui::App;
use quickfiles_core::devices::{Device, DeviceError, DeviceKind};
use quickfiles_core::protocol::AppEvent;
use crate::daemon;
use crate::features::tabs::TabExtension;
use crate::features::toasts::ToastExtension;
use crate::structs::{StateExtension, Toast};

// As on the keyboard, "0" comes after "9"
const DEVICE_KEYS: [char; 10] = ['1', '2', '3', '4', '5', '6', '7', '8', '9', '0'];

/// The key choosing the device at `index`; only the first ten have one.
pub fn device_key(index: usize) -> Option<char> {
    DEVICE_KEYS.get(index).copied()
}

pub fn device_index(key: char) -> Option<usize> {
    DEVICE_KEYS.iter().position(|k| *k == key)
}

pub fn init(cx: &mut App) {
    // Plugged in, removed, mounted or unmounted, also by other programs
    daemon::on_event(cx, |event, cx| {
        if event == AppEvent::DevicesChanged {
            cx.update_state(|state, cx| state.refresh_devices(cx));
        }
    });
}

pub fn device_icon(kind: DeviceKind) -> &'static str {
    match kind {
        DeviceKind::Root => "desktop-tower",
        DeviceKind::HardDrive => "hard-drives",
        DeviceKind::Disc => "disc",
        DeviceKind::Usb => "usb",
        DeviceKind::GoogleDrive => "google-drive-logo",
        DeviceKind::Unknown => "question-mark-boxed",
    }
}

/// The innermost device holding `path`: a disk mounted inside the root wins over the root.
pub fn device_containing<'a>(path: &Path, devices: &'a [Device]) -> Option<&'a Device> {
    devices.iter()
        .filter_map(|device| Some((device, device.mount_point.as_deref()?)))
        .filter(|(_, mount_point)| path.starts_with(mount_point))
        .max_by_key(|(_, mount_point)| mount_point.components().count())
        .map(|(device, _)| device)
}

/// Opens the device in the current tab, mounting it first when it isn't.
pub fn navigate_to_device(index: usize, cx: &mut App) {
    let Some(device) = cx.state().devices.read(cx).get(index).cloned() else {
        return;
    };
    let tab = cx.get_cur_tab();
    if let Some(path) = device.mount_point {
        tab.update(cx, |tab, cx| tab.navigate_to_item(path, None, cx));
        return;
    }
    cx.spawn(async move |cx| {
        let result = daemon::mount(device.id, cx).await;
        cx.update(|cx| {
            match result {
                Ok(path) => tab.update(cx, |tab, cx| tab.navigate_to_item(path, None, cx)),
                Err(e) => report(&format!("Could not mount {}", device.name), e, cx),
            }
            cx.update_state(|state, cx| state.refresh_devices(cx));
        });
    }).detach();
}

/// Ejects the device, and moves the tabs that were inside it to the home folder.
pub fn eject_device(index: usize, cx: &mut App) {
    let Some(device) = cx.state().devices.read(cx).get(index).cloned() else {
        return;
    };
    let Some(mount_point) = device.mount_point.filter(|_| device.ejectable) else {
        cx.toast(Toast::warning(format!("{} can't be ejected", device.name)));
        return;
    };
    cx.spawn(async move |cx| {
        let result = daemon::eject(device.id, cx).await;
        cx.update(|cx| {
            match result {
                Ok(()) => {
                    leave_folder(&mount_point, cx);
                    cx.toast(Toast::info(format!("{} was ejected", device.name)));
                }
                Err(e) => report(&format!("Could not eject {}", device.name), e, cx),
            }
            cx.update_state(|state, cx| state.refresh_devices(cx));
        });
    }).detach();
}

/// Moves the tabs inside `folder` to the home folder.
fn leave_folder(folder: &Path, cx: &mut App) {
    let home = std::env::home_dir().unwrap_or_else(|| cx.state().config.read(cx).start_folder());
    let tabs = cx.state().tabs.clone();
    for tab in tabs {
        if tab.read(cx).path().starts_with(folder) {
            tab.update(cx, |tab, cx| tab.navigate_to(home.clone(), cx));
        }
    }
}

/// Shows the error, unless the user closed the password dialog: they know.
fn report(message: &str, error: DeviceError, cx: &mut App) {
    if error != DeviceError::Cancelled {
        cx.toast(Toast::error(message.to_string()).details(error.to_string()));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn zero_is_the_tenth_device() {
        assert_eq!(device_index('1'), Some(0));
        assert_eq!(device_index('0'), Some(9));
        assert_eq!(device_index('a'), None);
        assert_eq!(device_key(9), Some('0'));
        assert_eq!(device_key(10), None);
    }

    #[test]
    fn the_innermost_device_holds_the_path() {
        let device = |mount_point: &str| Device {
            id: mount_point.to_string(),
            name: mount_point.to_string(),
            mount_point: Some(mount_point.into()),
            total: 0,
            available: 0,
            kind: DeviceKind::Unknown,
            filesystem: String::new(),
            ejectable: false,
        };
        let unmounted = Device { mount_point: None, ..device("/dev/sdc1") };
        let devices = [device("/"), device("/run/media/usb"), unmounted];
        let name = |path: &str| device_containing(Path::new(path), &devices).map(|device| device.name.as_str());
        assert_eq!(name("/run/media/usb/photos"), Some("/run/media/usb"));
        assert_eq!(name("/run/media/usb2"), Some("/"));
        assert_eq!(name("/home"), Some("/"));
        assert_eq!(device_containing(Path::new("/home"), &[]), None);
    }
}
