//! The paste shortcut, typed through a virtual keyboard (uinput). It works the same on X11 and
//! every Wayland compositor, which offer no common way to send keys to other apps, and needs
//! `/dev/uinput` to be writable (see `permissions`).
//!
//! The keys are physical positions read through the user's layout; V is in the same place on
//! QWERTY, QWERTZ and AZERTY keyboards, not on Dvorak.

use std::sync::{Mutex, PoisonError};
use std::thread;
use std::time::Duration;

use evdev::uinput::VirtualDevice;
use evdev::{AttributeSet, EventType, InputEvent, KeyCode};

/// A new virtual keyboard is ignored until the desktop has noticed it.
const NEW_DEVICE_SETTLE: Duration = Duration::from_millis(300);
/// Between pressing and releasing, so every app sees a real key press.
const HOLD: Duration = Duration::from_millis(10);

/// Terminals paste with Ctrl+Shift+V; Ctrl+V sends a control character to the shell.
const TERMINALS: [&str; 16] = [
    "org.gnome.terminal",
    "gnome-terminal",
    "org.gnome.console",
    "kgx",
    "org.kde.konsole",
    "konsole",
    "kitty",
    "alacritty",
    "org.wezfurlong.wezterm",
    "wezterm",
    "foot",
    "com.mitchellh.ghostty",
    "ghostty",
    "xfce4-terminal",
    "tilix",
    "terminator",
];

/// Ctrl+V, or Ctrl+Shift+V in terminals.
pub(super) fn press_paste(app_id: &str) -> Result<(), String> {
    static KEYBOARD: Mutex<Option<VirtualDevice>> = Mutex::new(None);
    let mut keyboard = KEYBOARD.lock().unwrap_or_else(PoisonError::into_inner);
    if keyboard.is_none() {
        *keyboard = Some(virtual_keyboard().map_err(|e| format!("no virtual keyboard: {e}"))?);
        thread::sleep(NEW_DEVICE_SETTLE);
    }
    let Some(device) = keyboard.as_mut() else {
        return Err("no virtual keyboard".into());
    };
    let mut keys = vec![KeyCode::KEY_LEFTCTRL];
    if is_terminal(app_id) {
        keys.push(KeyCode::KEY_LEFTSHIFT);
    }
    keys.push(KeyCode::KEY_V);

    let event = |key: &KeyCode, value: i32| InputEvent::new(EventType::KEY.0, key.0, value);
    let press: Vec<InputEvent> = keys.iter().map(|key| event(key, 1)).collect();
    let release: Vec<InputEvent> = keys.iter().rev().map(|key| event(key, 0)).collect();
    device.emit(&press).map_err(|e| e.to_string())?;
    thread::sleep(HOLD);
    device.emit(&release).map_err(|e| e.to_string())
}

fn virtual_keyboard() -> std::io::Result<VirtualDevice> {
    let keys: AttributeSet<KeyCode> =
        [KeyCode::KEY_LEFTCTRL, KeyCode::KEY_LEFTSHIFT, KeyCode::KEY_V].into_iter().collect();
    VirtualDevice::builder()?.name("Dao paste keyboard").with_keys(&keys)?.build()
}

fn is_terminal(app_id: &str) -> bool {
    let id = app_id.to_lowercase();
    TERMINALS.contains(&id.as_str())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn terminals_are_told_apart_by_app_id() {
        assert!(is_terminal("org.gnome.Terminal"));
        assert!(is_terminal("kitty"));
        assert!(!is_terminal("org.gnome.TextEditor"));
        assert!(!is_terminal(""));
    }
}
