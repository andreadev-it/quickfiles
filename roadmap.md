# Roadmap

This is a loose roadmap: not a fixed plan or a promise, but a list of what I would most like to bring to quickfiles, and it will change as the project evolves. The order inside each section is not a schedule.

## Next developments

- **Jump to the settings folder** using `CTRL-,` as a default keybind.
- **Jump to frequent folders**, like `z` and zoxide: typing part of a name enters the folder that matches it with the best score, combining how often and how recently it was visited.
- **Preview of text files and metadata**, next to the image preview that already exists, read in the background, with settings to choose what is previewed.
- **Automatic refresh** of the folders shown when they change on disk, whether the change comes from quickfiles or from another program.
- **Undo** of the file operations: rename, move, copy and delete.
- **Mount and unmount notifications**, so that the disks in the sidebar follow the ones plugged in or removed while the app is open.
- **Picker mode** (`--picker`): quickfiles as a file chooser, which prints the chosen paths and exits, for scripts and other programs. Files by default, folders only with `--directory`, several items with `--multiple`.
- **Live reload** of the configuration and the themes: changes to `config.json` and to the theme files apply without restarting.

## Other improvements

- Zip archive of the selected items.
- quickfiles as the system file chooser, the dialog other applications open to pick a file (through xdg-desktop-portal's `FileChooser` on Linux).
- Folders sorted by size: by number of items, or by total size computed by the daemon (today they are sorted by name among themselves).
- A log file for the app too, like the daemon's `daemon.log`.
- Command palette: show what each action does, taken from its documentation.
- Command palette: entries for the actions that take arguments, like sorting by a given key.
- Scroll margin around the current item, like Vim's `scrolloff` ([#1](https://github.com/andreadev-it/quickfiles/issues/1)).
- Dates formatted according to the user's locale ([#2](https://github.com/andreadev-it/quickfiles/issues/2)), and more columns: creation date, permissions.
- Renamed items stay in place until the next action ([#3](https://github.com/andreadev-it/quickfiles/issues/3)).
- Symbolic links to folders listed as files ([#4](https://github.com/andreadev-it/quickfiles/issues/4)).
- What to show for owner and permissions on Windows ([#5](https://github.com/andreadev-it/quickfiles/issues/5)).
- Visible warning when deleting permanently ([#6](https://github.com/andreadev-it/quickfiles/issues/6)).
- Simpler code to keep the current item after a delete ([#7](https://github.com/andreadev-it/quickfiles/issues/7)).
- Performance: profiling first, to measure where the time goes, then a review of the whole architecture if it shows a problem.
