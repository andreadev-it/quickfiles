---
name: daemon-client-domains
description: Use when adding or changing any quickfiles feature that reads or changes something outside the UI (files, folders, disks, remote or external file systems), or when deciding whether code belongs in quickfiles_daemon or quickfiles_ui. Defines which work the daemon does and which the client keeps.
---

# Daemon and client domains

quickfiles is split into two processes with separate responsibilities. Decide where new code goes by its domain, not by convenience.

## The daemon (`quickfiles_daemon`)

The daemon has two purposes: it keeps long-running actions alive when the UI is closed, and it gives the client one interface to every storage, whether local or remote. It owns every operation on the storages and whatever must outlive the UI:

- listing folders
- moving/renaming, copying, creating, trashing and deleting files and folders
- listing the mounted devices
- in the future: remote storages (SFTP, FTP...), watching folders for changes, and similar

## The client (`quickfiles_ui`)

The client is a view. It takes care of the UI and of itself:

- rendering, input, actions and their state
- its own files: keymap, markers, configuration
- opening files with the system's applications (`open_path`), and finding which applications can open them (`open_with`)

The client never reads or changes the user's files or the disks itself: no `LocalFs`, no `std::fs` on user files, no `sysinfo` in `quickfiles_ui`. It can ask the system directly for what its own responsibilities need, like the installed applications: don't split such work between the two processes.

## The code of each operating system (`quickfiles_platform`)

What every system does in its own way (the disks, the system's thumbnails, the applications that open a file) is in `quickfiles_platform`, which both the daemon and the client use, each for its own domain. Its public modules are the same everywhere and call `system`, the module of the current system: `linux`, `macos` and `windows` have the same functions, and only `lib.rs` chooses among them with `cfg`. The types that cross the socket stay in `quickfiles_core`.

## No local fallback

The daemon must always be there. When it can't be reached or disconnects, a request in the daemon's domain fails with an error delivered to its callback (later, never during the call). The client never does the work locally instead, and a request pending at disconnection is never repeated, because the daemon may already have done it.

## Adding an operation in the daemon's domain

1. Implement it in `quickfiles_core`: on the `Storage` trait (`storage.rs`, with `LocalFs` in `storage/local.rs`) when it concerns a file system, or in `quickfiles_platform` when each system does it in its own way (like `devices::list_devices`), otherwise as a core function. Errors that cross the socket are serializable enums with an `Io(String)` fallback (see `FileOpError`).
2. Add the `Request` variant, and a `Response` variant if no existing one fits, in `quickfiles_core/src/protocol.rs`. Paths use `#[serde(with = "crate::paths::native")]`.
3. Add one module per request in `quickfiles_daemon/src/handlers/`, a thin function that calls the core, and dispatch it in `handlers.rs`.
4. In `quickfiles_ui/src/daemon.rs`, add a public function that builds the request through `send_request`, stores its callback as a `Pending` variant, and handles it in `answer` and `disconnected`.
5. The UI calls that function and updates its entities when the answer arrives.
