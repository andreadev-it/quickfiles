//! On Windows quickfiles.exe is a GUI program, which has no console of its own.

/// Joins the console of the program that started this one, when there is one:
/// quickfiles.com, `cargo run`, a terminal. Started from Explorer or the Start
/// menu there is none, and the output goes nowhere.
#[cfg(windows)]
pub fn attach() {
    use std::ffi::c_void;

    type Handle = *mut c_void;
    const ATTACH_PARENT_PROCESS: u32 = u32::MAX;
    const STD_INPUT_HANDLE: u32 = -10i32 as u32;
    const STD_OUTPUT_HANDLE: u32 = -11i32 as u32;
    const STD_ERROR_HANDLE: u32 = -12i32 as u32;
    const GENERIC_READ: u32 = 0x8000_0000;
    const GENERIC_WRITE: u32 = 0x4000_0000;
    const FILE_SHARE_READ: u32 = 0x1;
    const FILE_SHARE_WRITE: u32 = 0x2;
    const OPEN_EXISTING: u32 = 3;
    const INVALID_HANDLE_VALUE: Handle = -1isize as Handle;

    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn AttachConsole(process_id: u32) -> i32;
        fn GetStdHandle(std_handle: u32) -> Handle;
        fn SetStdHandle(std_handle: u32, handle: Handle) -> i32;
        fn CreateFileW(name: *const u16, access: u32, share: u32, security: *const c_void,
            disposition: u32, flags: u32, template: Handle) -> Handle;
    }

    // SAFETY: plain Win32 calls, with a valid null-terminated name for CreateFileW
    unsafe {
        if AttachConsole(ATTACH_PARENT_PROCESS) == 0 {
            return;
        }
        // Handles the parent passed, like a pipe for `cd (quickfiles)`, stay;
        // the missing ones go to the console
        for (std_handle, name, access) in [
            (STD_INPUT_HANDLE, "CONIN$", GENERIC_READ | GENERIC_WRITE),
            (STD_OUTPUT_HANDLE, "CONOUT$", GENERIC_READ | GENERIC_WRITE),
            (STD_ERROR_HANDLE, "CONOUT$", GENERIC_READ | GENERIC_WRITE),
        ] {
            let current = GetStdHandle(std_handle);
            if !current.is_null() && current != INVALID_HANDLE_VALUE {
                continue;
            }
            let name: Vec<u16> = name.encode_utf16().chain([0]).collect();
            let handle = CreateFileW(name.as_ptr(), access, FILE_SHARE_READ | FILE_SHARE_WRITE,
                std::ptr::null(), OPEN_EXISTING, 0, std::ptr::null_mut());
            if handle != INVALID_HANDLE_VALUE {
                SetStdHandle(std_handle, handle);
            }
        }
    }
}

/// Elsewhere the program always has the terminal it was started from.
#[cfg(not(windows))]
pub fn attach() {}
