use std::path::Path;
use quickfiles_core::protocol::{RequestId, Response};
use quickfiles_core::storage::Storage;

pub fn delete(id: RequestId, path: &Path, storage: &impl Storage) -> Response {
    Response::FileOp { id, result: storage.delete(path) }
}
