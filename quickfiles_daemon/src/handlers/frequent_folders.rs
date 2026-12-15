use std::path::Path;
use quickfiles_core::protocol::{FrequentFolder, RequestId, Response};
use crate::visits::Visits;

pub fn frequent_folders(id: RequestId, visits: &Visits) -> Response {
    let folders = visits.ranked().into_iter().map(|path| FrequentFolder { path }).collect();
    Response::FrequentFolders { id, folders }
}

pub fn forget_folder(path: &Path, visits: &Visits) {
    visits.forget(path);
}
