use std::path::Path;
use quickfiles_core::protocol::{RequestId, Response};
use quickfiles_core::storage::Storage;

pub fn create_file(id: RequestId, path: &Path, storage: &impl Storage) -> Response {
    Response::FileOp { id, result: storage.create_file(path) }
}
