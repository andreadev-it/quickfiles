//! One module per request the daemon answers.

mod copy;
mod create_path;
mod delete;
mod inspect_item;
mod list_devices;
mod list_dir;
mod move_item;
mod thumbnail;
mod trash;
mod walk;

use quickfiles_core::protocol::{Request, Response};
use quickfiles_core::storage::Storage;

/// Answers `request` through `respond`: once, or many times for a walk.
/// Returns false as soon as `respond` does, when the client is gone or
/// doesn't want more answers.
pub fn handle(request: Request, storage: &(impl Storage + Sync), respond: &(dyn Fn(Response) -> bool + Sync)) -> bool {
    let response = match request {
        Request::ListDir { id, path } => list_dir::list_dir(id, &path, storage),
        Request::ListDevices { id } => list_devices::list_devices(id),
        Request::Move { id, from, to, overwrite } => move_item::move_item(id, &from, &to, overwrite, storage),
        Request::Copy { id, from, to, overwrite } => copy::copy(id, &from, &to, overwrite, storage),
        Request::CreatePath { id, folder, fragments, is_dir } => create_path::create_path(id, &folder, &fragments, is_dir, storage),
        Request::Trash { id, path } => trash::trash(id, &path, storage),
        Request::Delete { id, path } => delete::delete(id, &path, storage),
        Request::InspectItem { id, path } => inspect_item::inspect_item(id, &path, storage),
        Request::Thumbnail { id, path } => thumbnail::thumbnail(id, &path, storage),
        Request::Walk { id, root, options } => return walk::walk(id, &root, &options, storage, respond),
        // The server stops the request itself: there is nothing to answer
        Request::Cancel { .. } => return true,
    };
    respond(response)
}
