use quickfiles_core::devices::{self, MountPoint};
use quickfiles_core::protocol::{RequestId, Response};

pub fn mount(id: RequestId, device: &str) -> Response {
    Response::Mount { id, result: devices::mount(device).map(MountPoint) }
}
