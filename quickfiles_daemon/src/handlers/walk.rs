use std::path::Path;
use quickfiles_core::files::{WalkBatch, WalkOptions};
use quickfiles_core::protocol::{RequestId, Response};
use quickfiles_core::storage::Storage;

/// Answers with the items in batches while the walk goes on, then with a
/// last empty batch that is `done`; an error is the only answer.
pub fn walk(id: RequestId, root: &Path, options: &WalkOptions, storage: &impl Storage, respond: &(dyn Fn(Response) -> bool + Sync)) -> bool {
    let batch = |items, done, truncated| Response::Walk { id, result: Ok(WalkBatch { items, done, truncated }) };
    match storage.walk(root, options, &|items| respond(batch(items, false, false))) {
        Ok(truncated) => respond(batch(Vec::new(), true, truncated)),
        Err(e) => respond(Response::Walk { id, result: Err(e) }),
    }
}
