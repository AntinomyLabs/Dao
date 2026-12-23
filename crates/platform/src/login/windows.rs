//! Windows: a value under the user's Run key, listed in Task Manager › Startup apps.

use windows::Win32::Foundation::{ERROR_FILE_NOT_FOUND, ERROR_SUCCESS};
use windows::Win32::System::Registry::{
    HKEY_CURRENT_USER, REG_SZ, RRF_RT_REG_BINARY, RRF_RT_REG_SZ, RegDeleteKeyValueW, RegGetValueW, RegSetKeyValueW,
};
use windows::core::{HSTRING, PCWSTR, w};

use super::AT_LOGIN;
use crate::PlatformError;

const RUN: PCWSTR = w!(r"Software\Microsoft\Windows\CurrentVersion\Run");
const NAME: PCWSTR = w!("Dao");
/// Where Task Manager and Settings note what the user switched off there; the value above stays.
const SWITCHES: PCWSTR = w!(r"Software\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved\Run");

pub(super) fn is_on() -> Option<bool> {
    // SAFETY: only asks whether the value is there.
    let status = unsafe { RegGetValueW(HKEY_CURRENT_USER, RUN, NAME, RRF_RT_REG_SZ, None, None, None) };
    Some(status == ERROR_SUCCESS && !is_switched_off())
}

fn is_switched_off() -> bool {
    // a number whose lowest bit means "off", then the time of that
    let mut switch = [0u8; 12];
    let mut size = switch.len() as u32;
    let place = Some(switch.as_mut_ptr().cast());
    // SAFETY: `switch` is writable for `size` bytes, and no more than that is written.
    let status =
        unsafe { RegGetValueW(HKEY_CURRENT_USER, SWITCHES, NAME, RRF_RT_REG_BINARY, None, place, Some(&mut size)) };
    status == ERROR_SUCCESS && switch[0] & 1 == 1
}

pub(super) fn set(on: bool) -> Result<(), PlatformError> {
    let status = if on {
        let program = std::env::current_exe().map_err(|error| PlatformError::System(error.to_string()))?;
        let command = HSTRING::from(format!("\"{}\" {AT_LOGIN}", program.display()));
        // the size counts the terminating NUL, which an HSTRING has after its text
        let size = (command.len() + 1) * size_of::<u16>();
        // Without a note of its own it is on, also after the user had switched it off elsewhere.
        // SAFETY: names are valid, NUL-terminated wide strings.
        let _ = unsafe { RegDeleteKeyValueW(HKEY_CURRENT_USER, SWITCHES, NAME) };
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
