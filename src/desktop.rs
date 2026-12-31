//! Apply a finished PNG using the desktop's native tools.
use crate::Result;
use std::path::Path;

#[cfg(windows)]
pub fn apply(path: &Path) -> Result<()> {
    use std::{ffi::c_void, os::windows::ffi::OsStrExt};
    #[link(name = "user32")]
    unsafe extern "system" {
        fn SystemParametersInfoW(action: u32, param: u32, value: *const c_void, flags: u32) -> i32;
    }
    let wide: Vec<u16> = path.as_os_str().encode_wide().chain(Some(0)).collect();
    // SPI_SETDESKWALLPAPER, persist and notify the desktop. Windows copies the path.
    if unsafe { SystemParametersInfoW(20, 0, wide.as_ptr().cast(), 3) } == 0 {
        return Err(std::io::Error::last_os_error().into());
    }
    Ok(())
}

#[cfg(target_os = "macos")]
pub fn apply(path: &Path) -> Result<()> {
    crate::util::checked(
        std::process::Command::new("osascript")
            .args([
                "-e",
                "on run argv",
                "-e",
                "set wallpaper to POSIX file (item 1 of argv)",
                "-e",
                "tell application \"System Events\" to set picture of every desktop to wallpaper",
                "-e",
                "end run",
            ])
            .arg(path),
    )
}

#[cfg(windows)]
pub fn backend() -> Result<&'static str> {
    Ok("Windows (SystemParametersInfoW)")
}

#[cfg(target_os = "macos")]
pub fn backend() -> Result<&'static str> {
    if crate::util::available("osascript") {
        Ok("macOS (osascript; System Events permission may be needed)")
    } else {
        Err("osascript not found on PATH".into())
    }
}

#[cfg(not(any(windows, target_os = "macos")))]
mod linux;
#[cfg(not(any(windows, target_os = "macos")))]
pub use linux::{apply, backend};
