use gpui::App;
use crate::features::tabs::TabExtension;
use crate::structs::AppState;

/// Keys of the devices, in order: as on the keyboard, "0" comes after "9".
const DEVICE_KEYS: [char; 10] = ['1', '2', '3', '4', '5', '6', '7', '8', '9', '0'];

/// The key choosing the device at `index`; only the first ten have one.
pub fn device_key(index: usize) -> Option<char> {
    DEVICE_KEYS.get(index).copied()
}

/// The index of the device chosen by `key`, if it is a digit.
pub fn device_index(key: char) -> Option<usize> {
    DEVICE_KEYS.iter().position(|k| *k == key)
}

/// Navigates the current tab to the mount point of the device at `index`, if any.
pub fn navigate_to_device(index: usize, cx: &mut App) {
    let devices = cx.global::<AppState>().devices.read(cx);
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
}
