use std::path::Path;
use gpui::App;
use quickfiles_core::devices::{Device, DeviceKind};
use crate::features::tabs::TabExtension;
use crate::structs::StateExtension;

// As on the keyboard, "0" comes after "9"
const DEVICE_KEYS: [char; 10] = ['1', '2', '3', '4', '5', '6', '7', '8', '9', '0'];

/// The key choosing the device at `index`; only the first ten have one.
pub fn device_key(index: usize) -> Option<char> {
    DEVICE_KEYS.get(index).copied()
}

pub fn device_index(key: char) -> Option<usize> {
    DEVICE_KEYS.iter().position(|k| *k == key)
}

pub fn device_icon(kind: DeviceKind) -> &'static str {
    match kind {
        DeviceKind::Root => "desktop-tower",
        DeviceKind::HardDrive => "hard-drives",
        DeviceKind::Disc => "disc",
        DeviceKind::Usb => "usb",
        DeviceKind::Unknown => "question-mark-boxed",
    }
}

/// The innermost device holding `path`: a disk mounted inside the root wins over the root.
pub fn device_containing<'a>(path: &Path, devices: &'a [Device]) -> Option<&'a Device> {
    devices.iter()
        .filter(|device| path.starts_with(&device.mount_point))
        .max_by_key(|device| device.mount_point.components().count())
}

pub fn navigate_to_device(index: usize, cx: &mut App) {
    let devices = cx.state().devices.read(cx);
    let Some(path) = devices.get(index).map(|device| device.mount_point.clone()) else {
        return;
    };
    cx.get_cur_tab().update(cx, |tab, cx| tab.navigate_to_item(path, None, cx));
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
            name: mount_point.to_string(),
            mount_point: mount_point.into(),
            total: 0,
            available: 0,
            kind: DeviceKind::Unknown,
            filesystem: String::new(),
        };
        let devices = [device("/"), device("/run/media/usb")];
        let name = |path: &str| device_containing(Path::new(path), &devices).map(|device| device.name.as_str());
        assert_eq!(name("/run/media/usb/photos"), Some("/run/media/usb"));
        assert_eq!(name("/run/media/usb2"), Some("/"));
        assert_eq!(name("/home"), Some("/"));
        assert_eq!(device_containing(Path::new("/home"), &[]), None);
    }
}
