use quickfiles_core::devices::MountPoint;
use quickfiles_core::protocol::{RequestId, Response};
use quickfiles_platform::devices;

pub fn mount(id: RequestId, device: &str) -> Response {
    Response::Mount { id, result: devices::mount(device).map(MountPoint) }
}
