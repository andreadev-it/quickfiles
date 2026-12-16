# Quickfiles

A graphical file manager driven by the keyboard, with vim-style keys, counts and key sequences, in the spirit of TUIs like [`lf`](https://github.com/gokcehan/lf) and [`ranger`](https://github.com/ranger/ranger). Built in Rust with [GPUI](https://www.gpui.rs/).

> [!WARNING]
> Quickfiles is experimental software under constant development. Settings, key bindings, themes and any other behavior may change between builds without notice or a migration path.

## Features

- **Three panes**: the parent folder, the current folder and a preview of the current item (the content of a folder or the thumbnail of an image), with a sidebar of disks and markers.
- **Vim-style navigation**: `hjkl`, `gg`/`G`, `ctrl-d`/`ctrl-u`, a jump history with `ctrl-o`/`ctrl-i`, and counts (`5j`, `3k`, `2ctrl-o`).
- **Tabs**, each with its own folder, history and selection.
- **File operations**: copy, cut, paste, delete (to the trash or for good), rename, create files and folders. Files and folders can also be dragged with the mouse.
- **Selection** with the keyboard (`space`, `ctrl-a`) or the mouse (click, ctrl-click, shift-click).
- **Filter** as you type, with smart case and regular expressions.
- **Bulk rename**: find and replace in the names of the filtered items, with regex groups.
- **Markers**: remember a folder under a letter (`m a`) and jump back to it (`' a`), kept between runs.
- **Fuzzy pickers** for files, markers, themes, and a command palette with every action.
- **Jump to frequent folders** like zoxide: `ctrl-space` lists the folders you visit most often and most recently.
- **Configurable**: settings, key bindings and color themes in JSON files.
- **Shell integration**: on exit it prints the folder it was left in, so `cd "$(quickfiles)"` follows it.
- File operations, disks and thumbnails run in a background daemon, so the interface never waits on the disk.

## Installation

### Linux (x86_64)

Installs the latest version for the current user, in `~/.local`: the binary, the desktop entry, the icon and the man page.

```sh
curl -fsSL https://raw.githubusercontent.com/andreadev-it/quickfiles/main/packaging/linux/install.sh | bash
```

Run it again to update. To install a specific version, or `continuous` for the last build of `main`:

```sh
curl -fsSL https://raw.githubusercontent.com/andreadev-it/quickfiles/main/packaging/linux/install.sh | bash -s -- --version v1.2.3
```

To uninstall:

```sh
curl -fsSL https://raw.githubusercontent.com/andreadev-it/quickfiles/main/packaging/linux/install.sh | bash -s -- --uninstall
```

The uninstall asks whether to also delete the configuration, the themes and the markers (the default) or keep them for a later install.

### Windows (x86_64)

Installs the latest version for the current user, in `%LOCALAPPDATA%\Programs\quickfiles`, adds it to the user's `PATH` and creates a Start menu shortcut. No administrator rights are needed. In PowerShell:

```powershell
irm https://raw.githubusercontent.com/andreadev-it/quickfiles/main/packaging/windows/install.ps1 | iex
```

Run it again to update. To install a specific version, or `continuous` for the last build of `main`:

```powershell
& ([scriptblock]::Create((irm https://raw.githubusercontent.com/andreadev-it/quickfiles/main/packaging/windows/install.ps1))) -Version v1.2.3
```

To uninstall:

```powershell
& ([scriptblock]::Create((irm https://raw.githubusercontent.com/andreadev-it/quickfiles/main/packaging/windows/install.ps1))) -Uninstall
```

The uninstall asks whether to also delete the configuration, the themes and the markers (the default) or keep them for a later install.

### Prebuilt binaries

Each version is published as a [release](https://github.com/andreadev-it/quickfiles/releases/latest) with `quickfiles-linux-x86_64` and `quickfiles-windows-x86_64.zip`, each with its SHA-256 checksum.

On Windows, keep `quickfiles.exe` and `quickfiles.com` in the same folder: the shortcuts point to `quickfiles.exe`, while in a terminal you type `quickfiles`, without the extension.

Every commit on `main` is also built and published as the [`continuous` prerelease](https://github.com/andreadev-it/quickfiles/releases/tag/continuous), which is replaced at each build: it has the newest changes, but it is a development build, not a tested version.

### From source

You need a recent stable Rust toolchain; on Windows, the MSVC toolchain. On Linux, GPUI also needs some system libraries. On Debian and Ubuntu:

```sh
sudo apt install pkg-config cmake libfontconfig-dev libfreetype-dev \
    libwayland-dev libxkbcommon-dev libxkbcommon-x11-dev \
    libx11-xcb-dev libxcb1-dev libvulkan-dev
```

Then:

```sh
git clone https://github.com/andreadev-it/quickfiles.git
cd quickfiles
cargo build --release
./target/release/quickfiles
```

On Windows, to run it from a terminal as the prebuilt version does, copy `target\release\quickfiles_launcher.exe` next to `quickfiles.exe` as `quickfiles.com`.

## Usage

```sh
quickfiles              # opens the configured start folder
quickfiles ~/Projects   # opens a folder
cd "$(quickfiles)"      # changes the shell's folder to the one left open
```

### Main keybindings

> [!TIP]
> You don't need to memorize these keys:
> - Press **`?`** inside the app for a summary of the main keys.
> - Press **`ctrl-shift-p`** for the command palette, which lists every action with its keys.
> - Read the full manual with **`man quickfiles`**, or `man ./docs/quickfiles.1` from the repository.

| Keys | Action |
|---|---|
| `j` `k` / `h` `l` | Next and previous item / parent folder and enter |
| `enter` | Enter the folder or open the file |
| `O` | Open the file with another application |
| `gg` `G` | First and last item |
| `ctrl-o` `ctrl-i` | Back and forward in the history |
| `space` | Select the item |
| `y` `d` `p` | Copy, cut, paste |
| `delete` | Delete (to the trash) |
| `a` | Create a file, or a folder if the name ends with `/` |
| `f2` / `s` | Rename / rename from an empty name |
| `/` | Filter; `ctrl-h` in the filter for find and replace |
| `m` *letter* / `M` / `'` *letter* | Set a marker / set one without a letter / go to a marker |
| `ctrl-p` | Find a file in the subfolders |
| `ctrl-space` | Go to a folder visited often |
| `ctrl-t` `ctrl-w` `gt` `gT` | New tab, close tab, next and previous tab |
| `z h` `ctrl-b` | Show hidden files, show the sidebar |
| `ctrl-h` `ctrl-l` | Focus the sidebar, back to the files |
| `o n` `o s` `o m` | Sort by name, size, date |

## Configuration

Quickfiles reads its files from `~/.config/quickfiles/` on Linux, `%APPDATA%\andreadev\quickfiles\config\` on Windows and `~/Library/Application Support/it.andreadev.quickfiles/` on macOS:

- `config.json`: the settings, such as the start folder, hidden files, sorting and the delete mode.
- `keymap.json`: your key bindings, which replace the default ones they share a key with.
- `themes/`: the color themes, one JSON file each.

Every file can be started from its default content:

```sh
quickfiles default config   > ~/.config/quickfiles/config.json
quickfiles default keybinds > ~/.config/quickfiles/keymap.json
quickfiles default theme    > ~/.config/quickfiles/themes/my-theme.json
```

Key bindings can also open the current item with a specific application or run a command in the current folder. All the settings and actions are described in the man page.

## Roadmap

What comes next is in the [roadmap](roadmap.md).

## License

Quickfiles is free software, released under the [GNU General Public License v3.0 or later](LICENSE). You can use, study, change and share it freely. If you distribute a modified version or a project based on it, it must be released under the same license, with its source code.

The icons are from [Phosphor Icons](https://phosphoricons.com/), released under the [MIT License](assets/icons/LICENSE).
