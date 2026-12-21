//! Linux: nothing is asked for in a dialog. The hotkey reads keyboards through `/dev/input`
//! and the paste shortcut is typed through `/dev/uinput`, so both device nodes must be open
//! to the user. One udev rule grants both to whoever sits at the computer; packages install it.

use std::fs::{self, File, OpenOptions};

use super::{PermissionKind, PermissionState};

const UDEV_HINT: &str = "Allow keyboard access with a udev rule, e.g. in \
/etc/udev/rules.d/70-dao-input.rules:\n\
KERNEL==\"uinput\", TAG+=\"uaccess\"\n\
SUBSYSTEM==\"input\", KERNEL==\"event*\", TAG+=\"uaccess\"\n\
then run `sudo udevadm control --reload && sudo udevadm trigger` (no restart needed).";

pub(super) fn check(kind: PermissionKind) -> PermissionState {
    let granted = match kind {
        PermissionKind::Microphone => return PermissionState::NotNeeded,
        PermissionKind::Accessibility => can_type(),
        PermissionKind::InputMonitoring => can_read_keyboards(),
    };
    if granted { PermissionState::Granted } else { PermissionState::Denied }
}

/// No system prompt exists for device access; [`hint`] says what to do.
pub(super) fn request(_kind: PermissionKind) {}

pub(super) fn hint(kind: PermissionKind) -> Option<&'static str> {
    match check(kind) {
        PermissionState::Denied => Some(UDEV_HINT),
        _ => None,
    }
}

/// Some `/dev/input/event*` node can be read. Opening one reads nothing and grabs nothing.
fn can_read_keyboards() -> bool {
    let Ok(entries) = fs::read_dir("/dev/input") else {
        return false;
    };
    entries
        .flatten()
        .filter(|entry| entry.file_name().to_string_lossy().starts_with("event"))
        .any(|entry| File::open(entry.path()).is_ok())
}

/// `/dev/uinput` can be opened for writing, so a virtual keyboard can be created.
fn can_type() -> bool {
    OpenOptions::new().write(true).open("/dev/uinput").is_ok()
}
