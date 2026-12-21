//! Turns the key events `handy-keys` reports into what the tap rules need, or into a press of
//! a key combination.

use handy_keys::{Key, KeyEvent, Modifiers};

use super::HotkeyEvent;
use super::tap::KeyInput;

/// What `event` means for a tap of the modifier `trigger`; `None` for events that cannot affect
/// one (key releases).
pub(crate) fn classify(event: &KeyEvent, trigger: Modifiers) -> Option<KeyInput> {
    if let Some(changed) = event.changed_modifier {
        if changed != trigger {
            return Some(KeyInput::OtherModifier);
        }
        // Fn is left out: it is held on its own layer on Mac laptops and is not a shortcut.
        let others = event.modifiers & !(trigger | Modifiers::FN);
        if trigger == Modifiers::FN {
            return Some(KeyInput::Hotkey { down: event.is_key_down, others_held: !others.is_empty() });
        }
        return Some(KeyInput::Hotkey { down: event.is_key_down, others_held: !others.is_empty() });
    }
    match event.key {
        Some(Key::Escape) if event.is_key_down => Some(KeyInput::Escape),
        Some(_) if event.is_key_down => Some(KeyInput::OtherKey),
        _ => None,
    }
}

/// Tracks a key combination: it fires once when pressed, not again while held.
#[derive(Debug, Default)]
pub(crate) struct ComboPress {
    down: bool,
}

impl ComboPress {
    /// What `event` completes for `combo`: a press of it, or Escape.
    pub fn handle(&mut self, event: &KeyEvent, combo: handy_keys::Hotkey) -> Option<HotkeyEvent> {
        let key = event.key?;
        if key != combo.key? {
            return (key == Key::Escape && event.is_key_down).then_some(HotkeyEvent::Escape);
        }
        if !event.is_key_down {
            self.down = false;
            return None;
        }
        let pressed = !self.down && combo.modifiers.matches(event.modifiers);
        self.down = true;
        pressed.then_some(HotkeyEvent::Tap)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn modifier(changed: Modifiers, down: bool, held: Modifiers) -> KeyEvent {
        KeyEvent { modifiers: held, key: None, is_key_down: down, changed_modifier: Some(changed) }
    }

    fn key(key: Key, down: bool, held: Modifiers) -> KeyEvent {
        KeyEvent { modifiers: held, key: Some(key), is_key_down: down, changed_modifier: None }
    }

    #[test]
    fn right_alt_alone_is_the_hotkey_without_others() {
        let down = modifier(Modifiers::OPT_RIGHT, true, Modifiers::OPT_RIGHT);
        assert_eq!(classify(&down, Modifiers::OPT_RIGHT), Some(KeyInput::Hotkey { down: true, others_held: false }));
        let up = modifier(Modifiers::OPT_RIGHT, false, Modifiers::empty());
        assert_eq!(classify(&up, Modifiers::OPT_RIGHT), Some(KeyInput::Hotkey { down: false, others_held: false }));
    }

    #[test]
    fn the_left_key_of_the_same_kind_is_another_modifier() {
        let left = modifier(Modifiers::OPT_LEFT, true, Modifiers::OPT_LEFT);
        assert_eq!(classify(&left, Modifiers::OPT_RIGHT), Some(KeyInput::OtherModifier));
    }

    #[test]
    fn held_modifiers_are_reported_but_fn_is_not() {
        let with_cmd = modifier(Modifiers::CTRL_RIGHT, true, Modifiers::CTRL_RIGHT | Modifiers::CMD_LEFT);
        assert_eq!(
            classify(&with_cmd, Modifiers::CTRL_RIGHT),
            Some(KeyInput::Hotkey { down: true, others_held: true })
        );
        let with_fn = modifier(Modifiers::SHIFT_RIGHT, true, Modifiers::SHIFT_RIGHT | Modifiers::FN);
        assert_eq!(
            classify(&with_fn, Modifiers::SHIFT_RIGHT),
            Some(KeyInput::Hotkey { down: true, others_held: false })
        );
    }

    #[test]
    fn keys_and_clicks_count_on_press_only() {
        let held = Modifiers::OPT_RIGHT;
        assert_eq!(classify(&key(Key::V, true, held), Modifiers::OPT_RIGHT), Some(KeyInput::OtherKey));
        assert_eq!(classify(&key(Key::V, false, held), Modifiers::OPT_RIGHT), None);
        assert_eq!(classify(&key(Key::MouseLeft, true, held), Modifiers::OPT_RIGHT), Some(KeyInput::OtherKey));
        assert_eq!(classify(&key(Key::Escape, true, Modifiers::empty()), Modifiers::OPT_RIGHT), Some(KeyInput::Escape));
    }

    #[test]
    fn a_combo_fires_once_per_press_with_its_modifiers_only() {
        let combo: handy_keys::Hotkey = "Cmd+Shift+Space".parse().unwrap();
        let mut press = ComboPress::default();
        let held = Modifiers::CMD_LEFT | Modifiers::SHIFT_RIGHT;
        assert_eq!(press.handle(&key(Key::Space, true, held), combo), Some(HotkeyEvent::Tap));
        assert_eq!(press.handle(&key(Key::Space, true, held), combo), None, "held: repeats are not presses");
        assert_eq!(press.handle(&key(Key::Space, false, held), combo), None);
        assert_eq!(press.handle(&key(Key::Space, true, Modifiers::CMD_LEFT), combo), None, "Shift missing");
        assert_eq!(press.handle(&key(Key::Space, false, Modifiers::CMD_LEFT), combo), None);
        assert_eq!(press.handle(&key(Key::Space, true, held | Modifiers::CTRL_LEFT), combo), None, "Control too");
        assert_eq!(press.handle(&key(Key::Escape, true, Modifiers::empty()), combo), Some(HotkeyEvent::Escape));
    }

    #[test]
    fn fn_can_be_tapped_on_its_own() {
        let down = modifier(Modifiers::FN, true, Modifiers::FN);
        assert_eq!(classify(&down, Modifiers::FN), Some(KeyInput::Hotkey { down: true, others_held: false }));
    }
}
