---
name: user-docs
description: Use whenever writing or editing anything quickfiles' users read: the man page docs/quickfiles.1, the help dialog, the README, toasts and other messages in the app, release notes. It sets what belongs in them, how the program is used, and what stays out, how it works inside.
---

# Writing for the users

A guide for the users, like the man page, answers one question: **"How do I use the program?"** It never answers "How does the program work?". A user must understand it without knowing the operating system in depth, or more obscure topics like file systems, mounts, networking, D-Bus, sockets or processes.

## What goes in

- What the user can do, and how: the keys, the clicks, the menus, the options, the files they edit.
- What they see as a result, in a few words: "opening one mounts it", "ejecting a disk makes it safe to remove".
- What they need to know so that nothing surprises them: "the system may ask for your password".
- Their words, not the code's: "the marker of that letter", not "the marker whose key matches".

## What stays out

- How the program does it: which service or system call it uses (UDisks, polkit, sysinfo, the daemon's requests), the steps of an operation (unmounting every partition, locking the encrypted volumes, powering off the drive).
- The behavior any user expects anyway, or that only matters to whoever writes the code: where the focus goes after an action, that a list scrolls when it doesn't fit, which tabs move where, the order of the entries.
- The limits and edge cases of an implementation, unless a user would otherwise get stuck.
- Rules already stated elsewhere in the same guide.

## Example

Too much, from the sidebar's section of the man page:

> Ejecting a disk unmounts it and, when it can be pulled out, like a USB stick, also powers it off; the tabs that were inside it go to the home folder. When the system needs a password to mount or eject a disk, it asks for it in its own dialog.

What the user needs:

> Disks connected but not mounted are shown in gray: opening one mounts it. Ejecting a disk makes it safe to remove. The system may ask for your password.

## Check

Before finishing, read each new sentence and ask: would a user who never saw the code miss it if it were gone? If not, remove it. When in doubt, shorter is better.
