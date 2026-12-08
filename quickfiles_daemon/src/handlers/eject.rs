use quickfiles_core::devices;
use quickfiles_core::protocol::{RequestId, Response};

pub fn eject(id: RequestId, device: &str) -> Response {
    Response::Eject { id, result: devices::eject(device) }
}
