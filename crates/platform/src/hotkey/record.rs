//! "Press the key you want": turns the next keys the user presses into a hotkey. A modifier
//! pressed and released on its own is a tap of that side's key; a key pressed with modifiers
//! held is a combination; Escape alone gives up.

use handy_keys::{Key, KeyEvent, Modifiers};

use super::Hotkey;

/// What the user has pressed so far.
#[derive(Debug, Default)]
pub(crate) struct Recording {
    /// The one modifier down, if it may still become a tap.
    alone: Option<Modifiers>,
}

impl Recording {
    /// Feeds one event. `Some(Some(hotkey))` once one is complete, `Some(None)` when the user
    /// gave up with Escape, `None` while it goes on.
    pub fn feed(&mut self, event: &KeyEvent) -> Option<Option<Hotkey>> {
        if let Some(changed) = event.changed_modifier {
            let others = event.modifiers & !(changed | Modifiers::FN);
            if event.is_key_down {
                self.alone = (others.is_empty() && changed != Modifiers::empty()).then_some(changed);
            } else if self.alone == Some(changed) {
                return Some(Some(Hotkey::Tap(changed)));
            } else if event.modifiers.is_empty() {
                self.alone = None;
            }
            return None;
        }
        let key = event.key.filter(|_| event.is_key_down)?;
        self.alone = None;
        if key.to_string().starts_with("Mouse") {
            return None;
        }
        if key == Key::Escape && (event.modifiers & !Modifiers::FN).is_empty() {
            return Some(None);
        }
        Some(Some(Hotkey::combo(event.modifiers, key)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn modifier(changed: Modifiers, down: bool, held: Modifiers) -> KeyEvent {
        KeyEvent { modifiers: held, key: None, is_key_down: down, changed_modifier: Some(changed) }
    }

    fn key(key: Key, held: Modifiers) -> KeyEvent {
        KeyEvent { modifiers: held, key: Some(key), is_key_down: true, changed_modifier: None }
    }

    #[test]
    fn a_modifier_alone_is_a_tap_of_that_side() {
        let mut recording = Recording::default();
        assert_eq!(recording.feed(&modifier(Modifiers::CMD_RIGHT, true, Modifiers::CMD_RIGHT)), None);
        let done = recording.feed(&modifier(Modifiers::CMD_RIGHT, false, Modifiers::empty()));
        assert_eq!(done, Some(Some(Hotkey::Tap(Modifiers::CMD_RIGHT))));
    }

    #[test]
    fn two_modifiers_then_a_key_is_a_combo() {
        let mut recording = Recording::default();
        recording.feed(&modifier(Modifiers::CMD_LEFT, true, Modifiers::CMD_LEFT));
        let both = Modifiers::CMD_LEFT | Modifiers::SHIFT_LEFT;
        assert_eq!(recording.feed(&modifier(Modifiers::SHIFT_LEFT, true, both)), None);
        let done = recording.feed(&key(Key::Space, both)).unwrap().unwrap();
        assert_eq!(done.to_string(), "Shift+Cmd+Space");
    }

    #[test]
    fn releasing_one_of_two_modifiers_is_not_a_tap() {
        let mut recording = Recording::default();
        recording.feed(&modifier(Modifiers::CMD_LEFT, true, Modifiers::CMD_LEFT));
        let both = Modifiers::CMD_LEFT | Modifiers::OPT_LEFT;
        recording.feed(&modifier(Modifiers::OPT_LEFT, true, both));
        assert_eq!(recording.feed(&modifier(Modifiers::OPT_LEFT, false, Modifiers::CMD_LEFT)), None);
        assert_eq!(recording.feed(&modifier(Modifiers::CMD_LEFT, false, Modifiers::empty())), None);
    }

    #[test]
    fn escape_gives_up_and_clicks_are_ignored() {
        let mut recording = Recording::default();
        assert_eq!(recording.feed(&key(Key::MouseLeft, Modifiers::empty())), None);
        assert_eq!(recording.feed(&key(Key::Escape, Modifiers::empty())), Some(None));
        assert_eq!(recording.feed(&key(Key::Escape, Modifiers::CMD)).unwrap().unwrap().to_string(), "Cmd+Escape");
    }
}
