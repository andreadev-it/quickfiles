//! Ejecting the drives on Windows, as "Safely Remove Hardware" does: Windows
//! is asked to remove the disk's device, and refuses while a program uses it.
//! Windows also tells when a volume arrives or goes away.

use std::ffi::c_void;
use std::mem::size_of;
use std::path::Path;
use std::sync::mpsc::Sender;
use std::sync::{Mutex, PoisonError};
use windows::Win32::Devices::DeviceAndDriverInstallation::{
    CM_DEVNODE_STATUS_FLAGS, CM_Get_DevNode_Status, CM_Get_Parent, CM_NOTIFY_ACTION, CM_NOTIFY_EVENT_DATA,
    CM_NOTIFY_FILTER, CM_NOTIFY_FILTER_0, CM_NOTIFY_FILTER_0_0, CM_NOTIFY_FILTER_TYPE_DEVICEINTERFACE, CM_PROB,
    CM_Register_Notification, CM_Request_Device_EjectW, CR_SUCCESS, HCMNOTIFICATION,
    DIGCF_DEVICEINTERFACE, DIGCF_PRESENT, DN_REMOVABLE, HDEVINFO, PNP_VETO_TYPE, PNP_VetoTypeUnknown,
    SP_DEVICE_INTERFACE_DATA, SP_DEVICE_INTERFACE_DETAIL_DATA_W, SP_DEVINFO_DATA, SetupDiDestroyDeviceInfoList,
    SetupDiEnumDeviceInterfaces, SetupDiGetClassDevsW, SetupDiGetDeviceInterfaceDetailW,
};
use windows::Win32::Foundation::{CloseHandle, ERROR_ACCESS_DENIED, ERROR_SHARING_VIOLATION, GENERIC_READ, GENERIC_WRITE, HANDLE};
use windows::Win32::Storage::FileSystem::{
    BusType1394, BusTypeMmc, BusTypeSd, BusTypeUsb, CreateFileW, FILE_FLAGS_AND_ATTRIBUTES, FILE_SHARE_READ,
    FILE_SHARE_WRITE, OPEN_EXISTING,
};
use windows::Win32::System::IO::DeviceIoControl;
use windows::Win32::System::Ioctl::{
    FSCTL_DISMOUNT_VOLUME, FSCTL_LOCK_VOLUME, GUID_DEVINTERFACE_DISK, GUID_DEVINTERFACE_VOLUME, IOCTL_STORAGE_EJECT_MEDIA,
    IOCTL_STORAGE_GET_DEVICE_NUMBER, IOCTL_STORAGE_MEDIA_REMOVAL, IOCTL_STORAGE_QUERY_PROPERTY, PREVENT_MEDIA_REMOVAL,
    PropertyStandardQuery, STORAGE_DEVICE_DESCRIPTOR, STORAGE_DEVICE_NUMBER, STORAGE_PROPERTY_QUERY,
    StorageDeviceProperty,
};
use windows::core::PCWSTR;
use super::DeviceError;

/// Sends a message each time Windows tells that a volume arrived or went
/// away, from Windows' own threads, until the process ends. Returns at once.
pub(super) fn listen(sender: Sender<()>) {
    let filter = CM_NOTIFY_FILTER {
        cbSize: size_of::<CM_NOTIFY_FILTER>() as u32,
        FilterType: CM_NOTIFY_FILTER_TYPE_DEVICEINTERFACE,
        u: CM_NOTIFY_FILTER_0 { DeviceInterface: CM_NOTIFY_FILTER_0_0 { ClassGuid: GUID_DEVINTERFACE_VOLUME } },
        ..Default::default()
    };
    // Kept, like the registration, as long as the process: the callback may come at any time
    let context = Box::into_raw(Box::new(Mutex::new(sender)));
    let mut registration = HCMNOTIFICATION::default();
    let result = unsafe { CM_Register_Notification(&filter, Some(context as *const c_void), Some(volume_changed), &mut registration) };
    if result != CR_SUCCESS {
        log::warn!("Not watching the disks: error {}", result.0);
        drop(unsafe { Box::from_raw(context) });
    }
}

unsafe extern "system" fn volume_changed(_: HCMNOTIFICATION, context: *const c_void, _: CM_NOTIFY_ACTION, _: *const CM_NOTIFY_EVENT_DATA, _: u32) -> u32 {
    let sender = unsafe { &*(context as *const Mutex<Sender<()>>) };
    let _ = sender.lock().unwrap_or_else(PoisonError::into_inner).send(());
    0
}

/// Whether the drive at `mount_point` can be pulled out: a removable one,
/// like a USB stick, or a disk plugged in from outside, like a USB disk,
/// which Windows lists as fixed.
pub(super) fn can_eject(mount_point: &Path, removable: bool) -> bool {
    const EXTERNAL_BUSES: [windows::Win32::Storage::FileSystem::STORAGE_BUS_TYPE; 4] = [BusTypeUsb, BusType1394, BusTypeSd, BusTypeMmc];
    removable || Handle::open(&volume_path(mount_point), 0)
        .and_then(|volume| volume.descriptor())
        .is_ok_and(|descriptor| EXTERNAL_BUSES.contains(&descriptor.BusType))
}

/// Asks Windows to remove the device the drive is on; for a card in a reader
/// built into the computer, unmounts the card and ejects it.
pub(super) fn eject(mount_point: &Path) -> Result<(), DeviceError> {
    let path = volume_path(mount_point);
    let number = Handle::open(&path, 0)?.device_number()?;
    if let Some(device) = disk_device(&number).and_then(removable_ancestor) {
        return request_eject(device);
    }
    let volume = Handle::open(&path, (GENERIC_READ | GENERIC_WRITE).0)?;
    // Refused while a program has files open on it
    volume.control(FSCTL_LOCK_VOLUME, &()).map_err(|e| match e {
        DeviceError::NotAuthorized => DeviceError::Busy,
        e => e,
    })?;
    volume.control(FSCTL_DISMOUNT_VOLUME, &())?;
    // Some readers lock the card in: failing to unlock it doesn't stop the eject
    let _ = volume.control(IOCTL_STORAGE_MEDIA_REMOVAL, &PREVENT_MEDIA_REMOVAL { PreventMediaRemoval: false });
    volume.control(IOCTL_STORAGE_EJECT_MEDIA, &())
}

/// `\\.\E:` for `E:\`.
fn volume_path(mount_point: &Path) -> Vec<u16> {
    let drive = mount_point.as_os_str().to_string_lossy();
    format!(r"\\.\{}", drive.trim_end_matches('\\'))
        .encode_utf16()
        .chain([0])
        .collect()
}

struct Handle(HANDLE);

impl Handle {
    /// `access` 0 only queries the device, and needs no permission.
    fn open(path: &[u16], access: u32) -> Result<Self, DeviceError> {
        let handle = unsafe {
            CreateFileW(
                PCWSTR(path.as_ptr()),
                access,
                FILE_SHARE_READ | FILE_SHARE_WRITE,
                None,
                OPEN_EXISTING,
                FILE_FLAGS_AND_ATTRIBUTES(0),
                None,
            )
        };
        handle.map(Self).map_err(error)
    }

    fn control<T>(&self, code: u32, input: &T) -> Result<(), DeviceError> {
        let (pointer, size) = match size_of::<T>() {
            0 => (None, 0),
            size => (Some(input as *const T as *const _), size as u32),
        };
        let mut returned = 0;
        unsafe { DeviceIoControl(self.0, code, pointer, size, None, 0, Some(&mut returned), None) }.map_err(error)
    }

    fn query<T: Default>(&self, code: u32, input: Option<&STORAGE_PROPERTY_QUERY>) -> Result<T, DeviceError> {
        let mut output = T::default();
        let mut returned = 0;
        unsafe {
            DeviceIoControl(
                self.0,
                code,
                input.map(|input| input as *const STORAGE_PROPERTY_QUERY as *const _),
                input.map_or(0, |_| size_of::<STORAGE_PROPERTY_QUERY>() as u32),
                Some(&mut output as *mut T as *mut _),
                size_of::<T>() as u32,
                Some(&mut returned),
                None,
            )
        }
        .map_err(error)?;
        Ok(output)
    }

    /// Which disk the volume is on, as Windows numbers them.
    fn device_number(&self) -> Result<STORAGE_DEVICE_NUMBER, DeviceError> {
        self.query(IOCTL_STORAGE_GET_DEVICE_NUMBER, None)
    }

    /// Only its fixed part, which holds the bus: the strings after it are not read.
    fn descriptor(&self) -> Result<STORAGE_DEVICE_DESCRIPTOR, DeviceError> {
        let query = STORAGE_PROPERTY_QUERY {
            PropertyId: StorageDeviceProperty,
            QueryType: PropertyStandardQuery,
            ..Default::default()
        };
        self.query(IOCTL_STORAGE_QUERY_PROPERTY, Some(&query))
    }
}

impl Drop for Handle {
    fn drop(&mut self) {
        let _ = unsafe { CloseHandle(self.0) };
    }
}

/// The device of the disk numbered `number`, among the disks plugged in.
fn disk_device(number: &STORAGE_DEVICE_NUMBER) -> Option<u32> {
    let disks = DeviceList(unsafe {
        SetupDiGetClassDevsW(Some(&GUID_DEVINTERFACE_DISK), PCWSTR::null(), None, DIGCF_PRESENT | DIGCF_DEVICEINTERFACE)
    }.ok()?);
    (0..).map_while(|index| disks.interface(index)).flatten().find_map(|(path, device)| {
        let disk = Handle::open(&path, 0).and_then(|disk| disk.device_number()).ok()?;
        (disk.DeviceType == number.DeviceType && disk.DeviceNumber == number.DeviceNumber).then_some(device)
    })
}

struct DeviceList(HDEVINFO);

impl DeviceList {
    /// The path of the interface at `index`, to open it, and its device:
    /// `None` past the last one, `Some(None)` for one that can't be read.
    fn interface(&self, index: u32) -> Option<Option<(Vec<u16>, u32)>> {
        let mut interface = SP_DEVICE_INTERFACE_DATA { cbSize: size_of::<SP_DEVICE_INTERFACE_DATA>() as u32, ..Default::default() };
        unsafe { SetupDiEnumDeviceInterfaces(self.0, None, &GUID_DEVINTERFACE_DISK, index, &mut interface) }.ok()?;
        Some(self.details(&interface))
    }

    fn details(&self, interface: &SP_DEVICE_INTERFACE_DATA) -> Option<(Vec<u16>, u32)> {
        let mut size = 0;
        // Fails, telling how large the details are
        let _ = unsafe { SetupDiGetDeviceInterfaceDetailW(self.0, interface, None, 0, Some(&mut size), None) };
        // u64, to align the details
        let mut buffer = vec![0u64; (size as usize).div_ceil(8).max(1)];
        let details = buffer.as_mut_ptr() as *mut SP_DEVICE_INTERFACE_DETAIL_DATA_W;
        let mut device = SP_DEVINFO_DATA { cbSize: size_of::<SP_DEVINFO_DATA>() as u32, ..Default::default() };
        let path = unsafe {
            (*details).cbSize = size_of::<SP_DEVICE_INTERFACE_DETAIL_DATA_W>() as u32;
            SetupDiGetDeviceInterfaceDetailW(self.0, interface, Some(details), size, None, Some(&mut device)).ok()?;
            let start = std::ptr::addr_of!((*details).DevicePath) as *const u16;
            let len = (0..).take_while(|i| *start.add(*i) != 0).count();
            std::slice::from_raw_parts(start, len + 1).to_vec()
        };
        Some((path, device.DevInst))
    }
}

impl Drop for DeviceList {
    fn drop(&mut self) {
        let _ = unsafe { SetupDiDestroyDeviceInfoList(self.0) };
    }
}

/// The device itself or the first of its parents that can be removed, like
/// the USB storage a disk is on; `None` for a disk inside the computer.
fn removable_ancestor(device: u32) -> Option<u32> {
    let mut current = device;
    loop {
        let mut status = CM_DEVNODE_STATUS_FLAGS(0);
        let mut problem = CM_PROB(0);
        if unsafe { CM_Get_DevNode_Status(&mut status, &mut problem, current, 0) } == CR_SUCCESS
            && status.0 & DN_REMOVABLE.0 != 0
        {
            return Some(current);
        }
        let mut parent = 0;
        if unsafe { CM_Get_Parent(&mut parent, current, 0) } != CR_SUCCESS {
            return None;
        }
        current = parent;
    }
}

/// Windows refuses, with a veto, while a program has files open on it.
fn request_eject(device: u32) -> Result<(), DeviceError> {
    let mut veto = PNP_VETO_TYPE(0);
    // Passing the buffer keeps Windows from showing its own message
    let mut veto_name = [0u16; 260];
    let result = unsafe { CM_Request_Device_EjectW(device, Some(&mut veto), Some(&mut veto_name), 0) };
    if result == CR_SUCCESS && veto == PNP_VetoTypeUnknown {
        Ok(())
    } else if veto != PNP_VetoTypeUnknown {
        Err(DeviceError::Busy)
    } else {
        Err(DeviceError::Io(format!("Windows could not eject the device (error {})", result.0)))
    }
}

fn error(e: windows::core::Error) -> DeviceError {
    match e.code() {
        code if code == ERROR_SHARING_VIOLATION.to_hresult() => DeviceError::Busy,
        code if code == ERROR_ACCESS_DENIED.to_hresult() => DeviceError::NotAuthorized,
        _ => DeviceError::Io(e.message()),
    }
}
