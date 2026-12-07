use gpui::actions;

// Handled by `AppRoot`, which also moves the focus to the sidebar shown or away from the one hidden
actions!(quickfiles, [ToggleSidebar]);
