use windows::Win32::System::Com::{COINIT, CoInitializeEx, CoUninitialize};

/// Keeps COM initialized on this thread while the Shell is used.
pub struct Com;

impl Com {
    pub fn init(apartment: COINIT) -> windows::core::Result<Self> {
        // SAFETY: matched by CoUninitialize when dropped
        unsafe { CoInitializeEx(None, apartment) }.ok()?;
        Ok(Self)
    }
}

impl Drop for Com {
    fn drop(&mut self) {
        // SAFETY: COM was initialized by `init`
        unsafe { CoUninitialize() };
    }
}
