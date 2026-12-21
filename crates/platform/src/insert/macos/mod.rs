//! macOS: NSPasteboard, Cmd+V as CGEvents, and the input-source switch for CJK input methods.

mod clipboard;
mod input_source;
mod tis;

use dispatch2::run_on_main;
use objc2::MainThreadMarker;
use objc2_app_kit::NSApplicationActivationOptions;
use objc2_application_services::AXIsProcessTrusted;
use objc2_core_graphics::{CGEvent, CGEventFlags, CGEventSource, CGEventSourceStateID, CGEventTapLocation};

use crate::focus::FocusTarget;
use crate::focus::macos::{ax::attr, frontmost_pid, running_app};
pub(super) use clipboard::{holds, put_text, save_clipboard};
pub(super) use input_source::InputSwitch;
use tis::Source;

/// The V key on ANSI keyboards, used when the layout cannot be read.
const V_KEY: u16 = 9;

/// The restore needs the main thread, so only other threads may wait for it.
pub(super) fn can_wait_here() -> bool {
    MainThreadMarker::new().is_none()
}

pub(super) fn activate(target: &FocusTarget) {
    if frontmost_pid() == Some(target.pid) {
        return;
    }
    if let Some(app) = running_app(target.pid) {
        app.activateWithOptions(NSApplicationActivationOptions::empty());
    }
}

pub(super) fn refocus(target: &FocusTarget) {
    if let Some(element) = &target.handle.element {
        // Editors that ignore this still have keyboard focus in the field; the paste follows.
        element.set_bool(attr::FOCUSED, true);
    }
}

/// Sends Cmd+V to the app in front.
pub(super) fn press_paste(_target: &FocusTarget) -> Result<(), String> {
    // Without Accessibility the system drops posted keys without a word, and the text would
    // be lost when the clipboard is restored.
    // SAFETY: no arguments.
    if !unsafe { AXIsProcessTrusted() } {
        return Err("the Accessibility permission is missing".into());
    }
    // Non-US layouts can move V; use the key that types "v" in the current layout so the
    // shortcut stays Paste.
    let key = run_on_main(|_| Source::current_layout().and_then(|layout| layout.key_code_for('v'))).unwrap_or(V_KEY);
    let source = CGEventSource::new(CGEventSourceStateID::HIDSystemState);
    let event = |down: bool| {
        let event = CGEvent::new_keyboard_event(source.as_deref(), key, down)?;
        CGEvent::set_flags(Some(&event), CGEventFlags::MaskCommand);
        Some(event)
    };
    let (Some(down), Some(up)) = (event(true), event(false)) else {
        return Err("could not create the paste key events".into());
    };
    CGEvent::post(CGEventTapLocation::HIDEventTap, Some(&down));
    CGEvent::post(CGEventTapLocation::HIDEventTap, Some(&up));
    Ok(())
}
