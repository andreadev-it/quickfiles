use quickfiles_core::protocol::{RequestId, Response};
use quickfiles_platform::devices;

pub fn eject(id: RequestId, device: &str) -> Response {
    Response::Eject { id, result: devices::eject(device) }
}
