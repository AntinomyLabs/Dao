//! Linux: `arboard` for the clipboard, a uinput keyboard for the paste shortcut. Wayland lets
//! no app raise another's window, so the target is not brought forward; the paste goes to
//! whatever has focus, which is almost always still the field the user dictated into.

mod clipboard;
mod keyboard;
mod shortcut;

use atspi::proxy::component::ComponentProxyBlocking;

use crate::focus::FocusTarget;
use crate::focus::linux::bus;
pub(super) use clipboard::{holds, put_text, save_clipboard};
use shortcut::Shortcut;

/// Linux input methods (IBus, Fcitx) pass Ctrl+V through, so nothing is switched.
pub(super) struct InputSwitch;

impl InputSwitch {
    pub(super) fn to_plain() -> InputSwitch {
        InputSwitch
    }

    pub(super) fn is_switched(&self) -> bool {
        false
    }

    pub(super) fn restore(self) {}
}

pub(super) fn can_wait_here() -> bool {
    true
}

pub(super) fn activate(_target: &FocusTarget) {}

pub(super) fn refocus(target: &FocusTarget) {
    let (Some(connection), Some(element)) = (bus::connection(), &target.handle.element) else {
        return;
    };
    if let Some(component) = bus::proxy::<ComponentProxyBlocking>(&connection, element) {
        let _ = component.grab_focus();
    }
}

/// Not asked for here: Ctrl+C with nothing selected stops the program in a terminal. What the
/// field says has to do.
pub(super) fn copy_selection() -> Option<String> {
    None
}

/// As far as the hotkeys' listener has heard.
pub(super) fn is_modifier_held() -> bool {
    crate::hotkey::is_modifier_held()
}

pub(super) fn may_lose_keys(_target: &FocusTarget) -> bool {
    false
}

pub(super) fn press_paste(target: &FocusTarget) -> Result<(), String> {
    let shortcut = Shortcut::of(&target.app_id);
    if shortcut == Shortcut::ShiftInsert {
        clipboard::select_too();
    }
    keyboard::press(shortcut.keys())
}
