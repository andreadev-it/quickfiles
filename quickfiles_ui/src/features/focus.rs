//! Moving the focus between the panels side by side: the sidebar and the
//! current folder. `AppRoot` handles these actions, since it knows which
//! panels are shown.

use gpui::actions;

actions!(quickfiles, [
    /// Focuses the panel left of the focused one, if one is shown
    FocusLeft,
    /// Focuses the panel right of the focused one, if one is shown
    FocusRight,
]);
