use std::collections::BTreeMap;
use std::path::PathBuf;
use gpui::Context;

/// A remembered place: a folder and the item selected in it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Marker {
    pub path: PathBuf,
    pub selected: Option<String>,
}

/// Markers by letter, kept sorted for display.
#[derive(Debug, Default)]
pub struct Markers {
    markers: BTreeMap<char, Marker>,
}

impl Markers {
    pub fn get(&self, letter: char) -> Option<&Marker> {
        self.markers.get(&letter)
    }

    pub fn set(&mut self, letter: char, marker: Marker, cx: &mut Context<Self>) {
        self.markers.insert(letter, marker);
        cx.notify();
    }

    pub fn delete(&mut self, letter: char, cx: &mut Context<Self>) {
        if self.markers.remove(&letter).is_some() {
            cx.notify();
        }
    }

    pub fn iter(&self) -> impl Iterator<Item = (char, &Marker)> {
        self.markers.iter().map(|(letter, marker)| (*letter, marker))
    }
}
