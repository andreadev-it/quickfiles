use std::cmp::Ordering;
use std::time::SystemTime;
use chrono::{DateTime, Local};
use quickfiles_core::config::{SortKey, SortOrder};
use quickfiles_core::files::QuickItem;

/// Sorts `items` by `order`. Ties on the key are broken by name, and
/// `descending` reverses both, but not the folders coming first.
pub fn sort_items(items: &mut [QuickItem], order: &SortOrder) {
    items.sort_by(|a, b| {
        let folders_first = if order.directories_first {
            b.is_dir().cmp(&a.is_dir())
        } else {
            Ordering::Equal
        };
        let by_key = compare_by_key(a, b, order.key).then_with(|| a.file_name().cmp(&b.file_name()));
        folders_first.then(if order.descending { by_key.reverse() } else { by_key })
    });
}

fn compare_by_key(a: &QuickItem, b: &QuickItem, key: SortKey) -> Ordering {
    match key {
        SortKey::Name => Ordering::Equal,
        // Folders have no meaningful size: they come before the files and
        // are left to the name among themselves
        SortKey::Size => match (a.is_dir(), b.is_dir()) {
            (true, true) => Ordering::Equal,
            (true, false) => Ordering::Less,
            (false, true) => Ordering::Greater,
            (false, false) => a.size.cmp(&b.size),
        },
        SortKey::Modified => a.modified.cmp(&b.modified),
        SortKey::Created => a.created.cmp(&b.created),
        SortKey::Extension => a.extension().cmp(&b.extension()),
    }
}

/// A size in bytes for people: "512 B", "1.5 KB", "3.2 GB", in powers of 1024.
pub fn format_size(bytes: u64) -> String {
    const UNITS: [&str; 5] = ["KB", "MB", "GB", "TB", "PB"];
    if bytes < 1024 {
        return format!("{bytes} B");
    }
    let mut value = bytes as f64 / 1024.0;
    let mut unit = UNITS[0];
    for next in &UNITS[1..] {
        if value < 1024.0 {
            break;
        }
        value /= 1024.0;
        unit = next;
    }
    format!("{value:.1} {unit}")
}

/// A date and time in the local time zone, sortable as text.
pub fn format_date(time: SystemTime) -> String {
    DateTime::<Local>::from(time).format("%Y-%m-%d %H:%M").to_string()
}

#[cfg(test)]
mod format_tests {
    use super::*;

    #[test]
    fn sizes_use_the_largest_fitting_unit() {
        assert_eq!(format_size(512), "512 B");
        assert_eq!(format_size(1536), "1.5 KB");
        assert_eq!(format_size(3 * 1024 * 1024 * 1024), "3.0 GB");
    }
}
