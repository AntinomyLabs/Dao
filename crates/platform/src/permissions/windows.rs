//! Windows: only the microphone has a privacy switch; desktop apps need nothing else.

use windows::Win32::Foundation::ERROR_SUCCESS;
use windows::Win32::System::Registry::{HKEY, HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE, RRF_RT_REG_SZ, RegGetValueW};
use windows::Win32::UI::Shell::ShellExecuteW;
use windows::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;
use windows::core::{HSTRING, PCWSTR, w};

use super::{PermissionKind, PermissionState};

/// Where Settings › Privacy › Microphone keeps its switches.
const MICROPHONE_CONSENT: &str =
    r"Software\Microsoft\Windows\CurrentVersion\CapabilityAccessManager\ConsentStore\microphone";

pub(super) fn check(kind: PermissionKind) -> PermissionState {
    match kind {
        PermissionKind::Microphone => microphone(),
        PermissionKind::Accessibility | PermissionKind::InputMonitoring => PermissionState::NotNeeded,
    }
}

pub(super) fn request(kind: PermissionKind) {
    if kind == PermissionKind::Microphone {
        // SAFETY: all strings are valid, NUL-terminated wide strings.
        unsafe {
            ShellExecuteW(
                None,
                w!("open"),
                w!("ms-settings:privacy-microphone"),
                PCWSTR::null(),
                PCWSTR::null(),
                SW_SHOWNORMAL,
            )
        };
    }
}

pub(super) fn hint(_kind: PermissionKind) -> Option<&'static str> {
    None
}

/// Denied when any of the three switches is off: microphone access for this device, for this
/// user, or for desktop apps.
fn microphone() -> PermissionState {
    let switches = [
        (HKEY_LOCAL_MACHINE, MICROPHONE_CONSENT.to_owned()),
        (HKEY_CURRENT_USER, MICROPHONE_CONSENT.to_owned()),
        (HKEY_CURRENT_USER, format!(r"{MICROPHONE_CONSENT}\NonPackaged")),
    ];
    let denied =
        switches.iter().any(|(root, key)| read_string(*root, key, "Value").is_some_and(|value| value == "Deny"));
    if denied { PermissionState::Denied } else { PermissionState::Granted }
}

fn read_string(root: HKEY, key: &str, value: &str) -> Option<String> {
    let (key, value) = (HSTRING::from(key), HSTRING::from(value));
    let mut buffer = [0u16; 64];
    let mut size = size_of_val(&buffer) as u32;
    // SAFETY: `buffer` is writable for `size` bytes, and RegGetValueW writes at most that.
    let status = unsafe {
        RegGetValueW(root, &key, &value, RRF_RT_REG_SZ, None, Some(buffer.as_mut_ptr().cast()), Some(&mut size))
    };
    if status != ERROR_SUCCESS {
        return None;
    }
    let len = (size as usize / 2).saturating_sub(1).min(buffer.len());
    Some(String::from_utf16_lossy(&buffer[..len]))
}
