//! One module per request the daemon answers.

mod list_dir;

use quickfiles_core::protocol::{Request, Response};
use quickfiles_core::storage::Storage;

pub fn handle(request: Request, storage: &impl Storage) -> Response {
    match request {
        Request::ListDir { id, path } => list_dir::list_dir(id, &path, storage),
    }
}
