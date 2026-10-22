use quickfiles_core::devices;
use quickfiles_core::protocol::{RequestId, Response};

pub fn list_devices(id: RequestId) -> Response {
    Response::ListDevices { id, devices: devices::list_devices() }
}
