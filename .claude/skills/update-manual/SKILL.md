---
name: update-manual
description: Use after adding or changing any quickfiles feature or behavior a user can see or set: default keys (assets/keymaps/default.json), actions and their arguments, command line options and subcommands, config.json fields and defaults, themes, files and folders a user would edit, back up or look into, environment variables, exit status. Keeps the man page docs/quickfiles.1 (and the help dialog's key list) in line with the code.
---

# Keeping the manual up to date

`docs/quickfiles.1` is the man page (`man quickfiles`), written in English with the `man` macros. It documents everything a user can do or set. Whenever a change touches one of the sources below, update the matching section in the same piece of work, without waiting to be asked.

| What changed | Where it lives | Section of the man page |
|---|---|---|
| Command line arguments, subcommands, `default` files | `quickfiles/src/main.rs` (clap `Args`, `Command`, `DefaultFile`) | SYNOPSIS, OPTIONS, COMMANDS, EXIT STATUS |
| Default keys | `assets/keymaps/default.json` | KEY BINDINGS and its subsections, FILTER, MARKERS, PICKERS |
| Keys handled outside the keymap (text fields, pickers, dialogs, rename) | the components' `on_key_down` / `SpecialKey` handling | the section of that feature |
| Actions with arguments, counted actions, operators | `#[derive(Action)]` structs, `counted_actions!`, `Operator` | KEYMAP |
| Configuration fields and their defaults | `quickfiles_core/src/config.rs` (`Config` and nested structs, `Default` impls) | CONFIGURATION |
| Theme format or colors | `quickfiles_ui/src/structs/theme.rs` | THEMES |
| Files and folders a user would edit, back up or look into | `quickfiles_core/src/paths.rs` and the `*_FILE` constants | FILES |
| Environment variables | `quickfiles_core/src/logging.rs`, any `std::env::var` | ENVIRONMENT |

The manual is for users, not a description of everything the app does: FILES lists only what a user needs to know about or may want to customize (configuration, keymap, themes, markers, logs). Files the app keeps for itself, such as the last version run, stay out of it.

Also keep `HELP_SECTIONS` in `quickfiles_ui/src/features/help.rs` in line when a default key changes: the help dialog lists the main keys by hand.

## How to write it

- First load the `user-docs` skill: the manual says how to use the program, never how it works inside.
- Describe what the user sees and does, not the implementation. Read the code for the real defaults and values; never guess them.
- Follow the page's existing style: `.TP` entries with the key or option in `.B`, short sentences ending with a period, `.EX`/`.EE` for examples.
- Escape for roff: `\-` for every hyphen in options and keys, `\e` for a backslash, `\(ti` for `~`, `\(aq` and `\(dq` for quotes used as keys; a line starting with `.` or `'` needs `\&` first.
- Remove what no longer exists, not only add.
- Bump the date in the `.TH` line to today, and the version when the crate's version changed.

## Check

```sh
man --warnings=all -l docs/quickfiles.1 >/dev/null   # no output means no warnings
MANWIDTH=90 man -l docs/quickfiles.1 | col -b       # read the changed sections
```

In the summary to the user, say which sections of the man page changed.
