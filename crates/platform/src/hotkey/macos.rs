//! macOS: the system's own count of key presses. While a password field or a terminal has asked
//! for secure input, the event tap still gets the modifiers but not the keys; the count goes up
//! all the same.

use handy_keys::Modifiers;
use objc2_core_graphics::{CGEventSource, CGEventSourceStateID, CGEventType};

/// How many keys, modifiers aside, went down so far. `None` for Fn: tapped on its own it may send
/// a key itself, for what the Globe key is set to do.
pub(super) fn keys_counted(trigger: Modifiers) -> Option<u32> {
    let counted = || CGEventSource::counter_for_event_type(CGEventSourceStateID::HIDSystemState, CGEventType::KeyDown);
    (trigger != Modifiers::FN).then(counted)
}
