//! macOS: NSPasteboard, Cmd+V and Cmd+C as CGEvents, and the input-source switch for CJK input methods.

mod clipboard;
mod input_source;
mod tis;

use std::thread;
use std::time::{Duration, Instant};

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

/// Keys on ANSI keyboards, used when the layout cannot be read.
const C_KEY: u16 = 8;
const V_KEY: u16 = 9;
/// An app that has copied nothing by then has nothing selected.
const COPY_WAIT: Duration = Duration::from_millis(400);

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
        element.set_flag(attr::FOCUSED, true);
    }
}

/// Sends Cmd+V to the app in front.
pub(super) fn press_paste(_target: &FocusTarget) -> Result<(), String> {
    press_command('v', V_KEY)
}

/// What the app in front copies on Cmd+C. The clipboard is put back.
pub(super) fn copy_selection() -> Option<String> {
    let saved = save_clipboard()?;
    let before = clipboard::change_count();
    super::will_press_keys();
    if let Err(error) = press_command('c', C_KEY) {
        log::warn!("the selection could not be copied: {error}");
        return None;
    }
    let asked = Instant::now();
    let mut text = None;
    while text.is_none() && asked.elapsed() < COPY_WAIT {
        thread::sleep(Duration::from_millis(10));
        if clipboard::change_count() != before {
            text = clipboard::copied_text();
        }
    }
    if clipboard::change_count() != before {
        saved.restore();
    }
    text
}

/// Sends Command and the key that types `letter` to the app in front.
fn press_command(letter: char, ansi_key: u16) -> Result<(), String> {
    // Without Accessibility the system drops posted keys without a word, and the text would
    // be lost when the clipboard is restored.
    // SAFETY: no arguments.
    if !unsafe { AXIsProcessTrusted() } {
        return Err("the Accessibility permission is missing".into());
    }
    // Other layouts can move the letter; the key that types it now keeps the shortcut what it is.
    let key = run_on_main(move |_| Source::current_layout().and_then(|layout| layout.key_code_for(letter)));
    let key = key.unwrap_or(ansi_key);
    let source = CGEventSource::new(CGEventSourceStateID::HIDSystemState);
    let event = |down: bool| {
        let event = CGEvent::new_keyboard_event(source.as_deref(), key, down)?;
        CGEvent::set_flags(Some(&event), CGEventFlags::MaskCommand);
        Some(event)
    };
    let (Some(down), Some(up)) = (event(true), event(false)) else {
        return Err("could not create the key events".into());
    };
    CGEvent::post(CGEventTapLocation::HIDEventTap, Some(&down));
    CGEvent::post(CGEventTapLocation::HIDEventTap, Some(&up));
    Ok(())
}
