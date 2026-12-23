//! macOS: NSPasteboard, Cmd+V and Cmd+C as CGEvents, and the input-source switch for CJK input methods.

mod clipboard;
mod input_source;
mod late_copy;
mod tis;

use std::thread;
use std::time::{Duration, Instant};

use dispatch2::run_on_main;
use objc2::MainThreadMarker;
use objc2_app_kit::NSApplicationActivationOptions;
use objc2_application_services::AXIsProcessTrusted;
use objc2_core_graphics::{CGEvent, CGEventFlags, CGEventSource, CGEventSourceStateID, CGEventTapLocation};

use crate::focus::FocusTarget;
use crate::focus::macos::ax::{Element, attr};
use crate::focus::macos::{frontmost_pid, running_app};
pub(super) use clipboard::{holds, put_text, save_clipboard};
pub(super) use input_source::InputSwitch;
use tis::Source;

/// Keys on ANSI keyboards, used when the layout cannot be read.
const C_KEY: u16 = 8;
const V_KEY: u16 = 9;
/// An app that has copied nothing by then has nothing selected, or is busy (see `late_copy`).
const COPY_WAIT: Duration = Duration::from_millis(400);
/// An app asked to come forward is there by then, or it was not allowed to.
const ACTIVATE: Duration = Duration::from_millis(150);
/// A busy Mac may take this long to bring it.
const ACTIVATE_AT_LAST: Duration = Duration::from_millis(1_000);

/// The restore needs the main thread, so only other threads may wait for it.
pub(super) fn can_wait_here() -> bool {
    MainThreadMarker::new().is_none()
}

/// Returns once the app is in front, or will not come. Since macOS 14 the system may ignore an app
/// in the background that brings another one forward; Accessibility is a second way to ask.
pub(super) fn activate(target: &FocusTarget) {
    let is_in_front = || frontmost_pid() == Some(target.pid);
    if is_in_front() {
        return;
    }
    let Some(app) = running_app(target.pid) else { return };
    app.activateWithOptions(NSApplicationActivationOptions::empty());
    if wait_until(is_in_front, ACTIVATE) {
        return;
    }
    Element::application(target.pid).set_flag(attr::FRONTMOST, true);
    if !wait_until(is_in_front, ACTIVATE_AT_LAST - ACTIVATE) {
        log::info!("insert: the app did not come to the front");
    }
}

/// Whether `is_so` within `limit`.
fn wait_until(is_so: impl Fn() -> bool, limit: Duration) -> bool {
    let started = Instant::now();
    while !is_so() {
        if started.elapsed() >= limit {
            return false;
        }
        thread::sleep(Duration::from_millis(10));
    }
    true
}

pub(super) fn refocus(target: &FocusTarget) {
    if let Some(element) = &target.handle.element {
        // Editors that ignore this still have keyboard focus in the field; the paste follows.
        element.set_flag(attr::FOCUSED, true);
    }
}

/// Each key we press says that only Command is down, whatever the user holds.
pub(super) fn is_modifier_held() -> bool {
    false
}

pub(super) fn may_lose_keys(_target: &FocusTarget) -> bool {
    false
}

/// Sends Cmd+V to the app in front.
pub(super) fn press_paste(_target: &FocusTarget) -> Result<(), String> {
    press_command('v', V_KEY)
}

/// What the app in front copies on Cmd+C. The clipboard is put back.
pub(super) fn copy_selection() -> Option<String> {
    // The answer to an earlier question may still come, right after the one to this.
    let another_is_late = late_copy::stop();
    let mut saved = save_clipboard()?;
    super::will_press_keys();
    if let Err(error) = press_command('c', C_KEY) {
        log::warn!("the selection could not be copied: {error}");
        return None;
    }
    let asked = Instant::now();
    let mut text = None;
    while text.is_none() && asked.elapsed() < COPY_WAIT {
        thread::sleep(Duration::from_millis(10));
        if !saved.is_current() {
            text = clipboard::copied_text();
        }
    }
    let is_late = saved.is_current();
    if !is_late {
        saved.put_back();
    }
    if is_late || another_is_late {
        late_copy::expect(saved);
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
    let key = run_on_main(move |_| Source::current_layout().and_then(|layout| layout.key_code_with_command(letter)));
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

#[cfg(test)]
mod tests {
    use std::cell::Cell;

    use super::*;

    #[test]
    fn a_slow_app_is_waited_for_and_one_that_never_comes_is_not() {
        let looks = Cell::new(0);
        let comes_at_the_fourth = || looks.replace(looks.get() + 1) == 3;
        assert!(wait_until(comes_at_the_fourth, Duration::from_secs(10)));
        assert_eq!(looks.get(), 4);
        assert!(!wait_until(|| false, Duration::from_millis(30)));
    }
}
