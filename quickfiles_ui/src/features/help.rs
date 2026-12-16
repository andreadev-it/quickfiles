use gpui::actions;

actions!(quickfiles, [OpenHelp]);

pub struct HelpSection {
    pub title: &'static str,
    /// The alternative keys of each binding, then what they do
    pub bindings: &'static [(&'static [&'static str], &'static str)],
}

// Written from the default keymap: bindings changed by the user are not shown
pub const HELP_SECTIONS: &[HelpSection] = &[
    HelpSection {
        title: "Navigation",
        bindings: &[
            (&["j", "down"], "Next item"),
            (&["k", "up"], "Previous item"),
            (&["l", "enter"], "Open the folder or the file"),
            (&["O"], "Open the file with another application"),
            (&["h"], "Parent folder"),
            (&["0"], "Root of the disk"),
            (&["g g"], "First item"),
            (&["G"], "Last item"),
            (&["ctrl-d"], "Half a page down"),
            (&["ctrl-u"], "Half a page up"),
            (&["ctrl-o"], "Back in the history"),
            (&["ctrl-i"], "Forward in the history"),
            (&["5j"], "A count repeats the key: 5 items down"),
        ],
    },
    HelpSection {
        title: "Selection",
        bindings: &[
            (&["space"], "Select or unselect, then go to the next"),
            (&["ctrl-a"], "Select all"),
            (&["ctrl-alt-a"], "Select only the files"),
            (&["ctrl-shift-a"], "Select only the folders"),
            (&["escape"], "Clear the selection"),
        ],
    },
    HelpSection {
        title: "Files",
        bindings: &[
            (&["y"], "Copy"),
            (&["d"], "Cut"),
            (&["p"], "Paste into the current folder"),
            (&["c"], "Clear the clipboard"),
            (&["Y"], "Copy the path to the system clipboard"),
            (&["delete"], "Delete"),
            (&["ctrl-j"], "Operations running"),
            (&["a"], "Create a file, or a folder ending with /"),
            (&["f2"], "Rename"),
            (&["s"], "Rename from an empty name"),
            (&["ctrl-r", "f5"], "Reload the folder"),
        ],
    },
    HelpSection {
        title: "Filter",
        bindings: &[
            (&["/"], "Filter the items by name"),
            (&["ctrl-r"], "In the filter: regular expressions"),
            (&["ctrl-h"], "In the filter: find and replace"),
            (&["ctrl-j", "ctrl-k"], "In the filter: next or previous item"),
            (&["enter"], "Back to the list, keeping the filter"),
            (&["escape"], "Close the filter"),
        ],
    },
    HelpSection {
        title: "Markers",
        bindings: &[
            (&["m x"], "Mark the folder with the letter x"),
            (&["M"], "Mark the folder without a letter"),
            (&["' x"], "Go to the folder of marker x"),
            (&["' 1"], "Go to the first disk"),
            (&["\" x"], "Delete marker x"),
            (&["ctrl-m"], "Marker picker"),
        ],
    },
    HelpSection {
        title: "Sidebar",
        bindings: &[
            (&["ctrl-h"], "Focus the sidebar"),
            (&["ctrl-l"], "Back to the folder"),
            (&["j", "k"], "Next or previous marker or disk"),
            (&["enter"], "Open it"),
            (&["delete"], "Delete the marker"),
            (&["i"], "Change the marker's icon"),
            (&["e"], "Eject the disk"),
            (&["J", "K"], "Move the marker down or up"),
        ],
    },
    HelpSection {
        title: "Tabs",
        bindings: &[
            (&["ctrl-t", "t n"], "New tab"),
            (&["ctrl-w", "t c"], "Close the tab"),
            (&["ctrl-tab", "g t"], "Next tab"),
            (&["g T"], "Previous tab"),
        ],
    },
    HelpSection {
        title: "View",
        bindings: &[
            (&["z h"], "Hidden files"),
            (&["ctrl-b"], "Sidebar, focused when shown"),
            (&["ctrl-n"], "Relative line numbers"),
            (&["z s"], "Size column"),
            (&["z d"], "Date column"),
            (&["ctrl-k ctrl-t"], "Theme picker"),
        ],
    },
    HelpSection {
        title: "Sorting",
        bindings: &[
            (&["o n"], "By name"),
            (&["o s"], "By size"),
            (&["o m"], "By modification date"),
            (&["o c"], "By creation date"),
            (&["o t"], "By extension"),
            (&["o r"], "Reverse the order"),
            (&["o d"], "Folders first or mixed with files"),
        ],
    },
    HelpSection {
        title: "Search and commands",
        bindings: &[
            (&["ctrl-p"], "Find a file in the subfolders"),
            (&["ctrl-space"], "Go to a folder visited often"),
            (&["ctrl-shift-p"], "Command palette"),
            (&["?"], "This help"),
        ],
    },
];
