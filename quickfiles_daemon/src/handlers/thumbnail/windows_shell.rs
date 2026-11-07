//! Thumbnails from the Windows Shell, which keeps them in the cache of Explorer.

use std::ffi::c_void;
use std::fs;
use std::path::Path;
use windows::Win32::Foundation::SIZE;
use windows::Win32::Graphics::Gdi::{BI_RGB, BITMAP, BITMAPINFO, BITMAPINFOHEADER, CreateCompatibleDC, DIB_RGB_COLORS, DeleteDC, DeleteObject, GetDIBits, GetObjectW, HBITMAP};
use windows::Win32::System::Com::{COINIT_MULTITHREADED, CoInitializeEx, CoUninitialize};
use windows::Win32::UI::Shell::{IShellItemImageFactory, SHCreateItemFromParsingName, SIIGBF_RESIZETOFIT, SIIGBF_THUMBNAILONLY};
use windows::core::HSTRING;
use quickfiles_core::files::{FileOpError, THUMBNAIL_SIZE, Thumbnail, ThumbnailError};

pub fn thumbnail(path: &Path) -> Result<Thumbnail, ThumbnailError> {
    let path = std::path::absolute(path).map_err(FileOpError::from)?;
    // The Shell would only say that it has no thumbnail
    fs::metadata(&path).map_err(FileOpError::from)?;
    let _com = Com::init()?;
    // SAFETY: the path is a valid string, and no bind context is needed
    let factory: IShellItemImageFactory = unsafe { SHCreateItemFromParsingName(&HSTRING::from(path.as_os_str()), None) }
        .map_err(|_| ThumbnailError::UnsupportedFormat)?;
    let side = THUMBNAIL_SIZE as i32;
    // Without THUMBNAILONLY the Shell would answer with the icon of the file type
    // SAFETY: plain values
    let bitmap = unsafe { factory.GetImage(SIZE { cx: side, cy: side }, SIIGBF_THUMBNAILONLY | SIIGBF_RESIZETOFIT) }
        .map_err(|_| ThumbnailError::UnsupportedFormat)?;
    let thumbnail = thumbnail_of(bitmap);
    // SAFETY: the bitmap is ours and used no more
    unsafe {
        let _ = DeleteObject(bitmap.into());
    }
    thumbnail
}

/// Keeps COM initialized on this thread while the Shell is used.
struct Com;

impl Com {
    fn init() -> Result<Self, ThumbnailError> {
        // SAFETY: matched by CoUninitialize when dropped
        unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) }
            .ok()
            .map_err(|e| FileOpError::Io(e.message()))?;
        Ok(Self)
    }
}

impl Drop for Com {
    fn drop(&mut self) {
        // SAFETY: COM was initialized by `init`
        unsafe { CoUninitialize() };
    }
}

fn thumbnail_of(bitmap: HBITMAP) -> Result<Thumbnail, ThumbnailError> {
    let invalid = || ThumbnailError::InvalidImage("unreadable bitmap from the Shell".to_string());
    let mut info = BITMAP::default();
    // SAFETY: `info` has the size given
    let read = unsafe { GetObjectW(bitmap.into(), size_of::<BITMAP>() as i32, Some((&raw mut info).cast::<c_void>())) };
    if read == 0 {
        return Err(invalid());
    }
    let width = u32::try_from(info.bmWidth).map_err(|_| invalid())?;
    let height = u32::try_from(info.bmHeight).map_err(|_| invalid())?;
    let mut header = BITMAPINFO {
        bmiHeader: BITMAPINFOHEADER {
            biSize: size_of::<BITMAPINFOHEADER>() as u32,
            biWidth: info.bmWidth,
            // Negative for the rows from the top, as `Thumbnail` has them
            biHeight: -info.bmHeight,
            biPlanes: 1,
            biBitCount: 32,
            biCompression: BI_RGB.0,
            ..Default::default()
        },
        ..Default::default()
    };
    let mut pixels = vec![0u8; width as usize * height as usize * 4];
    // SAFETY: `pixels` holds the 32-bit rows `header` describes, and the DC is deleted right after
    let lines = unsafe {
        let dc = CreateCompatibleDC(None);
        let lines = GetDIBits(dc, bitmap, 0, height, Some(pixels.as_mut_ptr().cast()), &mut header, DIB_RGB_COLORS);
        let _ = DeleteDC(dc);
        lines
    };
    if lines != height as i32 {
        return Err(invalid());
    }
    Ok(Thumbnail { width, height, rgba: rgba_of_shell_bgra(pixels) })
}

/// The Shell gives premultiplied BGRA, and an alpha of 0 everywhere for images with no transparency.
fn rgba_of_shell_bgra(mut pixels: Vec<u8>) -> Vec<u8> {
    let has_alpha = pixels.chunks_exact(4).any(|pixel| pixel[3] != 0);
    for pixel in pixels.chunks_exact_mut(4) {
        pixel.swap(0, 2);
        if !has_alpha {
            pixel[3] = 255;
        } else if pixel[3] != 0 && pixel[3] != 255 {
            let alpha = u16::from(pixel[3]);
            for channel in &mut pixel[..3] {
                *channel = (u16::from(*channel) * 255 / alpha).min(255) as u8;
            }
        }
    }
    pixels
}
