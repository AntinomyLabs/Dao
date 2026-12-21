//! Windows: keeps a lone Alt from opening the focused app's menu bar, and a lone Windows key
//! from opening Start.
//!
//! Windows treats Alt pressed and released on its own as "go to the menu bar", and the Windows
//! key as "open Start". Pressing an unassigned key while either is down (the "menu mask"
//! AutoHotkey also uses) makes the release part of a shortcut instead. `handy-keys` does not report unassigned keys, so the tap rules
//! never see it. On AltGr layouts Right Alt opens no menus and the mask does nothing.

use windows::Win32::UI::Input::KeyboardAndMouse::{
    INPUT, INPUT_0, INPUT_KEYBOARD, KEYBD_EVENT_FLAGS, KEYBDINPUT, KEYEVENTF_KEYUP, SendInput, VIRTUAL_KEY,
};

use handy_keys::Modifiers;

/// Unassigned in every layout.
const MASK_KEY: VIRTUAL_KEY = VIRTUAL_KEY(0xE8);

/// Called when the tapped modifier goes down.
pub(super) fn on_hotkey_down(modifier: Modifiers) {
    if !modifier.intersects(Modifiers::OPT | Modifiers::CMD) {
        return;
    }
    let key = |flags: KEYBD_EVENT_FLAGS| INPUT {
        r#type: INPUT_KEYBOARD,
        Anonymous: INPUT_0 { ki: KEYBDINPUT { wVk: MASK_KEY, wScan: 0, dwFlags: flags, time: 0, dwExtraInfo: 0 } },
    };
    let inputs = [key(KEYBD_EVENT_FLAGS(0)), key(KEYEVENTF_KEYUP)];
    // SAFETY: `inputs` is a valid array of keyboard INPUTs and the size is that of one INPUT.
    let sent = unsafe { SendInput(&inputs, size_of::<INPUT>() as i32) };
    if sent as usize != inputs.len() {
        log::debug!("menu mask not sent; a lone Alt may open the menu bar");
    }
}
