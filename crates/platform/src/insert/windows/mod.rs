//! Windows: the Win32 clipboard, Ctrl+V through SendInput, and the foreground window.
//! Windows input methods take Ctrl+V as a shortcut, so no input switch is needed.

mod clipboard;

use windows::Win32::Foundation::HWND;
use windows::Win32::System::Threading::{AttachThreadInput, GetCurrentThreadId};
use windows::Win32::UI::Input::KeyboardAndMouse::{
    INPUT, INPUT_0, INPUT_KEYBOARD, KEYBD_EVENT_FLAGS, KEYBDINPUT, KEYEVENTF_KEYUP, SendInput, VIRTUAL_KEY, VK_CONTROL,
    VK_V,
};
use windows::Win32::UI::WindowsAndMessaging::{GetForegroundWindow, GetWindowThreadProcessId, SetForegroundWindow};

use crate::focus::FocusTarget;
pub(super) use clipboard::{holds, put_text, save_clipboard};

/// Nothing to switch on Windows.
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

pub(super) fn activate(target: &FocusTarget) {
    let window = HWND(target.handle.window as *mut _);
    // SAFETY: plain calls with a window handle; a stale handle only makes them fail.
    unsafe {
        let front = GetForegroundWindow();
        if front == window || SetForegroundWindow(window).as_bool() {
            return;
        }
        // Windows lets only the app in front give the focus away. Joining its input queue
        // for a moment makes this thread count as that app.
        let front_thread = GetWindowThreadProcessId(front, None);
        let this_thread = GetCurrentThreadId();
        if front_thread != 0 && AttachThreadInput(this_thread, front_thread, true).as_bool() {
            let _ = SetForegroundWindow(window);
            let _ = AttachThreadInput(this_thread, front_thread, false);
        }
    }
}

pub(super) fn refocus(target: &FocusTarget) {
    if let Some(element) = &target.handle.element {
        crate::com::ensure_mta();
        let _ = element.0.set_focus();
    }
}

/// Not asked for here: Ctrl+C with nothing selected stops the program in a terminal. What the
/// field says has to do.
pub(super) fn copy_selection() -> Option<String> {
    None
}

/// Sends Ctrl+V to the window in front. Virtual key V means "the key that types v" in every
/// layout, so this stays Paste on any keyboard.
pub(super) fn press_paste(_target: &FocusTarget) -> Result<(), String> {
    let inputs = [key(VK_CONTROL, false), key(VK_V, false), key(VK_V, true), key(VK_CONTROL, true)];
    // SAFETY: `inputs` is a valid array of keyboard INPUTs and the size is that of one INPUT.
    let sent = unsafe { SendInput(&inputs, size_of::<INPUT>() as i32) };
    if sent as usize == inputs.len() {
        Ok(())
    } else {
        Err("Windows blocked the paste keys (the app may run as administrator)".into())
    }
}

fn key(key: VIRTUAL_KEY, up: bool) -> INPUT {
    let flags = if up { KEYEVENTF_KEYUP } else { KEYBD_EVENT_FLAGS(0) };
    INPUT {
        r#type: INPUT_KEYBOARD,
        Anonymous: INPUT_0 { ki: KEYBDINPUT { wVk: key, wScan: 0, dwFlags: flags, time: 0, dwExtraInfo: 0 } },
    }
}
