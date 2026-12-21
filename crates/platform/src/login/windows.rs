//! Windows: a value under the user's Run key, listed in Task Manager › Startup apps.

use windows::Win32::Foundation::{ERROR_FILE_NOT_FOUND, ERROR_SUCCESS};
use windows::Win32::System::Registry::{
    HKEY_CURRENT_USER, REG_SZ, RRF_RT_REG_SZ, RegDeleteKeyValueW, RegGetValueW, RegSetKeyValueW,
};
use windows::core::{HSTRING, PCWSTR, w};

use super::AT_LOGIN;
use crate::PlatformError;

const RUN: PCWSTR = w!(r"Software\Microsoft\Windows\CurrentVersion\Run");
const NAME: PCWSTR = w!("Dao");

pub(super) fn is_on() -> Option<bool> {
    // SAFETY: only asks whether the value is there.
    let status = unsafe { RegGetValueW(HKEY_CURRENT_USER, RUN, NAME, RRF_RT_REG_SZ, None, None, None) };
    Some(status == ERROR_SUCCESS)
}

pub(super) fn set(on: bool) -> Result<(), PlatformError> {
    let status = if on {
        let program = std::env::current_exe().map_err(|error| PlatformError::System(error.to_string()))?;
        let command = HSTRING::from(format!("\"{}\" {AT_LOGIN}", program.display()));
        // the size counts the terminating NUL, which an HSTRING has after its text
        let size = (command.len() + 1) * size_of::<u16>();
        // SAFETY: `command` is readable for `size` bytes.
        unsafe { RegSetKeyValueW(HKEY_CURRENT_USER, RUN, NAME, REG_SZ.0, Some(command.as_ptr().cast()), size as u32) }
    } else {
        // SAFETY: names are valid, NUL-terminated wide strings.
        unsafe { RegDeleteKeyValueW(HKEY_CURRENT_USER, RUN, NAME) }
    };
    if status == ERROR_SUCCESS || (!on && status == ERROR_FILE_NOT_FOUND) {
        Ok(())
    } else {
        Err(PlatformError::System(format!("the Run key could not be changed (error {})", status.0)))
    }
}
