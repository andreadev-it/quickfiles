use quickfiles_core::protocol::{RequestId, Response};
use quickfiles_platform::devices;

pub fn list_devices(id: RequestId) -> Response {
    Response::ListDevices { id, devices: devices::list_devices() }
}
