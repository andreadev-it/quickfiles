use std::path::Path;
use quickfiles_core::protocol::{RequestId, Response};
use quickfiles_core::storage::Storage;

pub fn copy(id: RequestId, from: &Path, to: &Path, overwrite: bool, storage: &impl Storage) -> Response {
    Response::FileOp { id, result: storage.copy(from, to, overwrite) }
}
