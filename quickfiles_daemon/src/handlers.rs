//! One module per request the daemon answers.

mod eject;
mod file_ops;
mod frequent_folders;
mod inspect_item;
mod list_devices;
mod list_dir;
mod mount;
mod thumbnail;
mod walk;

use quickfiles_core::protocol::{Request, Response};
use quickfiles_core::storage::Storage;
use crate::jobs::Jobs;
use crate::visits::Visits;

/// The folders the users go to, and the client asking.
#[derive(Clone, Copy)]
pub(crate) struct ClientVisits<'a> {
    pub visits: &'a Visits,
    pub client: u64,
}

/// Answers `request` through `respond`: once, or many times for a walk or
/// file operations. Returns false as soon as `respond` does, when the client
/// is gone or doesn't want more answers, except for file operations: those
/// are all done anyway, showing their progress in `jobs`.
pub(crate) fn handle(request: Request, storage: &(impl Storage + Sync), jobs: &Jobs, visits: ClientVisits, respond: &(dyn Fn(Response) -> bool + Sync)) -> bool {
    let response = match request {
        Request::ListDir { id, path, is_navigation } => list_dir::list_dir(id, &path, is_navigation, storage, visits),
        Request::FrequentFolders { id } => frequent_folders::frequent_folders(id, visits.visits),
        Request::ForgetFolder { path } => {
            frequent_folders::forget_folder(&path, visits.visits);
            return true;
        }
        Request::ListDevices { id } => list_devices::list_devices(id),
        Request::Mount { id, device } => mount::mount(id, &device),
        Request::Eject { id, device } => eject::eject(id, &device),
        Request::InspectItem { id, path } => inspect_item::inspect_item(id, &path, storage),
        Request::Thumbnail { id, path } => thumbnail::thumbnail(id, &path, storage),
        Request::Walk { id, root, options } => return walk::walk(id, &root, &options, storage, respond),
        Request::FileOps { id, ops } => return file_ops::file_ops(id, ops, storage, jobs, respond),
        // The server stops the request or passes the event on itself: there is nothing to answer
        Request::Cancel { .. } | Request::Broadcast { .. } => return true,
    };
    respond(response)
}
