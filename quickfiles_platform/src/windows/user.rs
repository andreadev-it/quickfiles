use std::ffi::c_void;
use std::io;
use windows::Win32::Foundation::{HANDLE, HLOCAL, LocalFree};
use windows::Win32::Security::Authorization::ConvertSidToStringSidW;
use windows::Win32::Security::{GetTokenInformation, TOKEN_USER, TokenUser};
use windows::core::PWSTR;

// What `GetCurrentProcessToken` returns, missing from `windows`: it needs no closing
const CURRENT_PROCESS_TOKEN: HANDLE = HANDLE(-4isize as *mut c_void);

pub fn get_user_id() -> io::Result<String> {
    let mut len = 0;
    // Fails on purpose, to know the length needed
    // SAFETY: without a buffer, only `len` is written
    let _ = unsafe { GetTokenInformation(CURRENT_PROCESS_TOKEN, TokenUser, None, 0, &mut len) };
    // Not of bytes: TOKEN_USER holds a pointer, and they might not be aligned for it
    let mut buffer = vec![0u64; (len as usize).div_ceil(size_of::<u64>())];
    let mut text = PWSTR::null();
    // SAFETY: the buffer is long enough and aligned, and outlives the SID, which is inside it.
    // `text` is freed once, after copying it
    unsafe {
        GetTokenInformation(CURRENT_PROCESS_TOKEN, TokenUser, Some(buffer.as_mut_ptr().cast()), len, &mut len)?;
        ConvertSidToStringSidW((*buffer.as_ptr().cast::<TOKEN_USER>()).User.Sid, &mut text)?;
        let id = text.to_string();
        LocalFree(Some(HLOCAL(text.0.cast())));
        id.map_err(io::Error::other)
    }
}
