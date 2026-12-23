//! Linux: nothing is asked for in a dialog. The hotkey reads keyboards through `/dev/input`
//! and the paste shortcut is typed through `/dev/uinput`, so both device nodes must be open
//! to the user. A udev rule grants both to whoever sits at the computer (`linux/70-dao-input.rules`).

use std::fs::{self, File, OpenOptions};

use super::{PermissionKind, PermissionState};

/// What the packages install (`tauri.conf.json`). It is needed by hand after building 道 yourself,
/// or with an AppImage, which installs nothing.
const RULES: &str = include_str!("../../linux/70-dao-input.rules");

pub(super) fn check(kind: PermissionKind) -> PermissionState {
    let granted = match kind {
        PermissionKind::Microphone => return PermissionState::NotNeeded,
        PermissionKind::Accessibility => can_type(),
        PermissionKind::InputMonitoring => can_read_keyboards(),
    };
    if granted { PermissionState::Granted } else { PermissionState::Denied }
}

/// No system prompt exists for device access; [`command`] is what there is.
pub(super) fn request(_kind: PermissionKind) {}

/// In one line, to be pasted into a terminal.
pub(super) fn command() -> String {
    let rules = RULES.lines().filter(|line| !line.starts_with('#')).map(|rule| format!("'{rule}'"));
    let rules = rules.collect::<Vec<_>>().join(" ");
    format!(
        "printf '%s\\n' {rules} | sudo tee /etc/udev/rules.d/70-dao-input.rules \
         && sudo udevadm control --reload && sudo udevadm trigger"
    )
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_command_writes_the_rules_as_they_are() {
        let command = command();
        assert!(!command.contains('\n') && !command.contains('#'), "one line: {command}");
        for rule in ["KERNEL==\"uinput\"", "SUBSYSTEM==\"input\""] {
            assert!(command.contains(&format!("'{rule}")), "{rule} in {command}");
        }
        assert!(!RULES.contains('\''), "it would end the quotes");
    }
}
