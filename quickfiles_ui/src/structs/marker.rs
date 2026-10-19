use std::path::PathBuf;

/// A remembered place: a folder and the item selected in it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Marker {
    pub path: PathBuf,
    pub selected: Option<String>,
}
