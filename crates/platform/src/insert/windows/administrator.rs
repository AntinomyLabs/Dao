//! Whether an app runs as administrator.

use std::os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle};

use windows::Win32::Foundation::HANDLE;
use windows::Win32::Security::{GetTokenInformation, TOKEN_ELEVATION, TOKEN_QUERY, TokenElevation};
use windows::Win32::System::Threading::{OpenProcess, OpenProcessToken, PROCESS_QUERY_LIMITED_INFORMATION};

/// Also true when Windows will not say, which it does about apps with more rights than ours.
pub(super) fn is_one(pid: u32) -> bool {
    is_elevated(pid).unwrap_or(true)
}

fn is_elevated(pid: u32) -> Option<bool> {
    // SAFETY: a plain call; the handle it returns is ours alone.
    let process =
        unsafe { OwnedHandle::from_raw_handle(OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid).ok()?.0) };
    let mut token = HANDLE::default();
    // SAFETY: `process` is open, and `token` a valid place for the handle, which is ours alone.
    let token = unsafe {
        OpenProcessToken(HANDLE(process.as_raw_handle()), TOKEN_QUERY, &mut token).ok()?;
        OwnedHandle::from_raw_handle(token.0)
    };
    let mut elevation = TOKEN_ELEVATION::default();
    let mut size = size_of::<TOKEN_ELEVATION>() as u32;
    // SAFETY: `elevation` is writable for `size` bytes, which is what this question is answered in.
    unsafe {
        let place = std::ptr::from_mut(&mut elevation).cast();
        GetTokenInformation(HANDLE(token.as_raw_handle()), TokenElevation, Some(place), size, &mut size).ok()?;
    }
    Some(elevation.TokenIsElevated != 0)
}
