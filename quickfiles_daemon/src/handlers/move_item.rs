use std::path::Path;
use quickfiles_core::protocol::{RequestId, Response};
use quickfiles_core::storage::Storage;

pub fn move_item(id: RequestId, from: &Path, to: &Path, overwrite: bool, storage: &impl Storage) -> Response {
    Response::FileOp { id, result: storage.move_item(from, to, overwrite) }
}
