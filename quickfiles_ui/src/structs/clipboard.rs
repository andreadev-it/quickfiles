use std::collections::BTreeSet;
use std::path::PathBuf;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ClipboardOperation {
    Cut,
    Copy,
}

/// Items cut or copied, waiting to be pasted in a folder of any tab.
#[derive(Clone, Debug)]
pub struct Clipboard {
    pub operation: ClipboardOperation,
    /// Never empty: an empty clipboard is `None` in `AppState`
    pub paths: BTreeSet<PathBuf>,
}

impl Clipboard {
    /// How `path` is in the clipboard, if it is.
    pub fn operation_on(&self, path: &std::path::Path) -> Option<ClipboardOperation> {
        self.paths.contains(path).then_some(self.operation)
    }
}
