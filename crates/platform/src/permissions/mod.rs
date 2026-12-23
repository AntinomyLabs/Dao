//! What the user has allowed 道 to do, and asking for the rest.
//!
//! | | macOS | Windows | Linux |
//! | --- | --- | --- | --- |
//! | Microphone | asked | privacy setting | not needed |
//! | Accessibility (read fields, paste, hotkey) | asked | not needed | `/dev/uinput` writable |
//! | Input monitoring (hotkey) | not needed: the hotkey uses Accessibility | not needed | `/dev/input` readable |

#[cfg(target_os = "linux")]
mod linux;
#[cfg(target_os = "macos")]
mod macos;
#[cfg(target_os = "windows")]
mod windows;

#[cfg(target_os = "linux")]
use linux as sys;
#[cfg(target_os = "macos")]
use macos as sys;
#[cfg(target_os = "windows")]
use windows as sys;

use serde::{Deserialize, Serialize};

/// Something the system asks the user to allow.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum PermissionKind {
    Microphone,
    /// Reading other apps' fields and windows, and sending the paste shortcut.
    Accessibility,
    /// Hearing the hotkey while other apps are in front.
    InputMonitoring,
}

impl PermissionKind {
    pub const ALL: [PermissionKind; 3] =
        [PermissionKind::Microphone, PermissionKind::Accessibility, PermissionKind::InputMonitoring];
}

/// Where a permission stands.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum PermissionState {
    Granted,
    Denied,
    /// Never asked; asking shows the system prompt.
    NotDetermined,
    /// This system does not ask for it.
    NotNeeded,
}

impl PermissionState {
    /// Granted, or nothing to grant.
    pub fn is_ok(self) -> bool {
        matches!(self, PermissionState::Granted | PermissionState::NotNeeded)
    }
}

/// Where `kind` stands now. Quick, and never shows anything.
pub fn check(kind: PermissionKind) -> PermissionState {
    sys::check(kind)
}

/// Shows the system prompt for `kind` where there is one, otherwise opens the system settings
/// page where it is granted. Returns at once; call [`check`] later to see the answer.
pub fn request(kind: PermissionKind) {
    sys::request(kind);
}

/// The command with which the user grants whatever is missing in a terminal, on systems where 道
/// cannot ask (Linux device access). `None` where [`request`] does the job.
pub fn command() -> Option<String> {
    #[cfg(target_os = "linux")]
    return Some(linux::command());
    #[cfg(not(target_os = "linux"))]
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_match_the_ui() {
        let kinds = PermissionKind::ALL.map(|kind| serde_json::to_string(&kind).unwrap());
        assert_eq!(kinds, ["\"microphone\"", "\"accessibility\"", "\"inputMonitoring\""]);
        let state = serde_json::to_string(&PermissionState::NotDetermined).unwrap();
        assert_eq!(state, "\"notDetermined\"");
    }

    #[test]
    fn checking_never_panics() {
        for kind in PermissionKind::ALL {
            let _ = check(kind);
        }
    }
}
