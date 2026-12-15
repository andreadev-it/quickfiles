use std::path::Path;
use quickfiles_core::protocol::{RequestId, Response};
use quickfiles_core::storage::Storage;
use crate::handlers::ClientVisits;

/// A navigation also tells the visits where the client went.
pub fn list_dir(id: RequestId, path: &Path, is_navigation: bool, storage: &impl Storage, visits: ClientVisits) -> Response {
    let result = storage.list_dir(path);
    if is_navigation {
        visits.visits.navigated(visits.client, path, &result);
    }
    Response::ListDir { id, result }
}
