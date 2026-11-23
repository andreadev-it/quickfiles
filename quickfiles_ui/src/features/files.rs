use std::cmp::Ordering;
use chrono::{DateTime, Local, Utc};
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

pub fn sort_key_icon(key: SortKey) -> &'static str {
    match key {
        SortKey::Name => "text-aa",
        SortKey::Size => "scales",
        SortKey::Modified => "calendar",
        SortKey::Created => "calendar-plus",
        SortKey::Extension => "brackets-curly",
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
pub fn format_date(time: DateTime<Utc>) -> String {
    time.with_timezone(&Local).format("%Y-%m-%d %H:%M").to_string()
}

/// A Unix mode as `ls -l` shows it, like "drwxr-xr-x".
pub fn format_mode(mode: u32) -> String {
    let kind = match mode & 0o170000 {
        0o040000 => 'd',
        0o120000 => 'l',
        0o020000 => 'c',
        0o060000 => 'b',
        0o010000 => 'p',
        0o140000 => 's',
        _ => '-',
    };
    // Each class: its read, write and execute bits, then the special bit shown in place of x
    let classes = [(6, 0o4000, 's'), (3, 0o2000, 's'), (0, 0o1000, 't')];
    let mut text = String::from(kind);
    for (shift, special, letter) in classes {
        let bits = (mode >> shift) & 0o7;
        text.push(if bits & 0o4 != 0 { 'r' } else { '-' });
        text.push(if bits & 0o2 != 0 { 'w' } else { '-' });
        text.push(match (bits & 0o1 != 0, mode & special != 0) {
            (true, true) => letter,
            (false, true) => letter.to_ascii_uppercase(),
            (true, false) => 'x',
            (false, false) => '-',
        });
    }
    text
}

#[cfg(test)]
mod format_tests {
    use super::*;

    #[test]
    fn modes_read_like_ls() {
        assert_eq!(format_mode(0o040755), "drwxr-xr-x");
        assert_eq!(format_mode(0o100644), "-rw-r--r--");
        assert_eq!(format_mode(0o120777), "lrwxrwxrwx");
        assert_eq!(format_mode(0o104755), "-rwsr-xr-x");
        assert_eq!(format_mode(0o041777), "drwxrwxrwt");
        assert_eq!(format_mode(0o041776), "drwxrwxrwT");
    }

    #[test]
    fn sizes_use_the_largest_fitting_unit() {
        assert_eq!(format_size(512), "512 B");
        assert_eq!(format_size(1536), "1.5 KB");
        assert_eq!(format_size(3 * 1024 * 1024 * 1024), "3.0 GB");
    }
}
