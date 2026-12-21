//! Tells a tap of the hotkey on its own from the same key used as part of a shortcut.
//!
//! Ported from ElegantWhisper's `ShortcutDetector`. A tap is the hotkey pressed and released
//! with nothing else in between: no other key, no other modifier, and no other modifier
//! already held when it went down. That keeps Option+key, Option-click, Cmd+V and every other
//! shortcut working as before. Some uses of a held modifier send no key event, such as scrolling
//! and the volume keys, so a long hold is not a tap either. No clock and no system calls here,
//! so the rules are tested directly.

use std::time::{Duration, Instant};

use super::HotkeyEvent;

/// One key event, reduced to what the rules need.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum KeyInput {
    /// The hotkey went down or up. `others_held`: another modifier (Command, Control,
    /// Option/Alt or Shift on either side) was held at that moment.
    Hotkey { down: bool, others_held: bool },
    /// Another modifier went down or up.
    OtherModifier,
    /// Any other key, or a mouse button, went down.
    OtherKey,
    /// Escape went down.
    Escape,
}

/// Tracks one press of the hotkey.
#[derive(Debug, Default)]
pub(crate) struct TapDetector {
    /// Since when the hotkey is down.
    down: Option<Instant>,
    /// Something else happened since it went down, so its release is not a tap.
    spoiled: bool,
}

impl TapDetector {
    /// Held longer than this, the hotkey was meant for something else.
    const LONGEST: Duration = Duration::from_millis(1_000);

    /// Feeds one event that came at `now`; returns what it completed, if anything.
    pub fn handle(&mut self, input: KeyInput, now: Instant) -> Option<HotkeyEvent> {
        match input {
            KeyInput::Hotkey { down: true, others_held } => {
                // Held keys repeat on some systems; only the first press counts.
                if self.down.is_none() {
                    self.down = Some(now);
                    self.spoiled = others_held;
                }
                None
            }
            KeyInput::Hotkey { down: false, .. } => {
                // A release without a press we saw (e.g. pressed before we started) is not a tap.
                let short = self.down.is_some_and(|since| now.saturating_duration_since(since) <= Self::LONGEST);
                let tapped = short && !self.spoiled;
                self.reset();
                tapped.then_some(HotkeyEvent::Tap)
            }
            KeyInput::OtherModifier | KeyInput::OtherKey => {
                if self.down.is_some() {
                    self.spoiled = true;
                }
                None
            }
            KeyInput::Escape => {
                self.reset();
                Some(HotkeyEvent::Escape)
            }
        }
    }

    /// Forgets a press in progress.
    pub fn reset(&mut self) {
        *self = Self::default();
    }
}

/// Ignores a tap that follows the previous one too closely to be meant as a second tap
/// (a bouncing key, or one event reported twice).
#[derive(Debug, Default)]
pub(crate) struct Debounce {
    last: Option<Instant>,
}

impl Debounce {
    const GAP: Duration = Duration::from_millis(250);

    /// True when a tap at `now` should count, and remembers it.
    pub fn allow(&mut self, now: Instant) -> bool {
        if self.last.is_some_and(|last| now.saturating_duration_since(last) <= Self::GAP) {
            return false;
        }
        self.last = Some(now);
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const DOWN: KeyInput = KeyInput::Hotkey { down: true, others_held: false };
    const UP: KeyInput = KeyInput::Hotkey { down: false, others_held: false };

    fn run(inputs: &[KeyInput]) -> Vec<HotkeyEvent> {
        let mut detector = TapDetector::default();
        let now = Instant::now();
        inputs.iter().filter_map(|&input| detector.handle(input, now)).collect()
    }

    #[test]
    fn hotkey_alone_taps_on_release() {
        let mut detector = TapDetector::default();
        let now = Instant::now();
        assert_eq!(detector.handle(DOWN, now), None);
        assert_eq!(detector.handle(UP, now + Duration::from_millis(300)), Some(HotkeyEvent::Tap));
    }

    #[test]
    fn a_long_hold_is_not_a_tap() {
        // Control held to zoom with the scroll wheel, Option held for a fine step of the volume
        let mut detector = TapDetector::default();
        let now = Instant::now();
        assert_eq!(detector.handle(DOWN, now), None);
        assert_eq!(detector.handle(UP, now + Duration::from_millis(1_400)), None);
        assert_eq!(detector.handle(DOWN, now + Duration::from_millis(1_500)), None);
        assert_eq!(detector.handle(UP, now + Duration::from_millis(1_600)), Some(HotkeyEvent::Tap));
    }

    #[test]
    fn other_modifiers_alone_never_tap() {
        // Left Command, Left Option, both Commands: none of them is the hotkey.
        assert!(run(&[KeyInput::OtherModifier, KeyInput::OtherModifier]).is_empty());
    }

    #[test]
    fn shortcut_with_the_hotkey_does_not_tap() {
        // Option+V, Option+Arrow, …
        assert!(run(&[DOWN, KeyInput::OtherKey, UP]).is_empty());
    }

    #[test]
    fn hotkey_pressed_while_another_modifier_is_held_does_not_tap() {
        // Command held, then the hotkey (the HID-state tests of the Swift app).
        let cmd_held = KeyInput::Hotkey { down: true, others_held: true };
        assert!(run(&[KeyInput::OtherModifier, cmd_held, UP]).is_empty());
    }

    #[test]
    fn modifier_pressed_or_released_during_the_hotkey_does_not_tap() {
        assert!(run(&[DOWN, KeyInput::OtherModifier, UP]).is_empty());
        let shift_held = KeyInput::Hotkey { down: true, others_held: true };
        let shift_released_first = KeyInput::Hotkey { down: false, others_held: false };
        assert!(run(&[shift_held, KeyInput::OtherModifier, shift_released_first]).is_empty());
    }

    #[test]
    fn escape_cancels_and_resets() {
        assert_eq!(run(&[DOWN, KeyInput::Escape, UP]), vec![HotkeyEvent::Escape]);
        assert_eq!(run(&[KeyInput::Escape]), vec![HotkeyEvent::Escape]);
    }

    #[test]
    fn stray_release_does_not_tap() {
        assert!(run(&[UP, UP]).is_empty());
    }

    #[test]
    fn repeated_press_while_held_still_taps_once() {
        assert_eq!(run(&[DOWN, DOWN, DOWN, UP]), vec![HotkeyEvent::Tap]);
    }

    #[test]
    fn a_spoiled_press_does_not_spoil_the_next_one() {
        assert_eq!(run(&[DOWN, KeyInput::OtherKey, UP, DOWN, UP]), vec![HotkeyEvent::Tap]);
    }

    #[test]
    fn keys_typed_between_presses_do_not_matter() {
        assert_eq!(run(&[KeyInput::OtherKey, KeyInput::OtherModifier, DOWN, UP]), vec![HotkeyEvent::Tap]);
    }

    #[test]
    fn debounce_ignores_a_second_tap_within_the_gap() {
        let start = Instant::now();
        let mut debounce = Debounce::default();
        assert!(debounce.allow(start));
        assert!(!debounce.allow(start + Duration::from_millis(100)));
        assert!(debounce.allow(start + Duration::from_millis(400)));
    }
}
