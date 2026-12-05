//! One module per request the daemon answers.

mod create_path;
mod file_ops;
mod inspect_item;
mod list_devices;
mod list_dir;
mod thumbnail;
mod walk;

use quickfiles_core::protocol::{Request, Response};
use quickfiles_core::storage::Storage;
use crate::jobs::Jobs;

/// Answers `request` through `respond`: once, or many times for a walk or
/// file operations. Returns false as soon as `respond` does, when the client
/// is gone or doesn't want more answers, except for file operations: those
/// are all done anyway, showing their progress in `jobs`.
pub(crate) fn handle(request: Request, storage: &(impl Storage + Sync), jobs: &Jobs, respond: &(dyn Fn(Response) -> bool + Sync)) -> bool {
    let response = match request {
        Request::ListDir { id, path } => list_dir::list_dir(id, &path, storage),
        Request::ListDevices { id } => list_devices::list_devices(id),
        Request::CreatePath { id, folder, fragments, is_dir } => create_path::create_path(id, &folder, &fragments, is_dir, storage),
        Request::InspectItem { id, path } => inspect_item::inspect_item(id, &path, storage),
        Request::Thumbnail { id, path } => thumbnail::thumbnail(id, &path, storage),
        Request::Walk { id, root, options } => return walk::walk(id, &root, &options, storage, respond),
        Request::FileOps { id, ops } => return file_ops::file_ops(id, ops, storage, jobs, respond),
        // The server stops the request itself: there is nothing to answer
        Request::Cancel { .. } => return true,
    };
    respond(response)
}
