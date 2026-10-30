use std::path::Path;
use quickfiles_core::protocol::{RequestId, Response};
use quickfiles_core::storage::Storage;

pub fn inspect_item(id: RequestId, path: &Path, storage: &impl Storage) -> Response {
    Response::InspectItem { id, result: storage.inspect_item(path) }
}
