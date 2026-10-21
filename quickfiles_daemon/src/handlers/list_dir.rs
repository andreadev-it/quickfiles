use std::path::Path;
use quickfiles_core::protocol::{RequestId, Response};
use quickfiles_core::storage::Storage;

pub fn list_dir(id: RequestId, path: &Path, storage: &impl Storage) -> Response {
    Response::ListDir { id, result: storage.list_dir(path) }
}
