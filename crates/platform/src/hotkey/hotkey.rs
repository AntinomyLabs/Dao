//! A key the user picked, to dictate or to rewrite, and how it is written in the settings.
//!
//! Two kinds: a modifier tapped on its own ("rightAlt", "leftCmd", "fn"), which takes nothing
//! away from shortcuts, or a key combination ("Cmd+Shift+Space", "F5"), which the app in front
//! then never sees.

use std::fmt;
use std::str::FromStr;

use handy_keys::{Key, Modifiers};
use serde::{Deserialize, Deserializer, Serialize, Serializer};

/// The key, or keys, that start and stop a recording.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Hotkey {
    /// One modifier, on one side, pressed and released with nothing else in between.
    Tap(Modifiers),
    /// A key, with any modifiers on either side, pressed together.
    Combo(handy_keys::Hotkey),
}

impl Default for Hotkey {
    /// Right Option on a Mac, Right Alt (AltGr) elsewhere: rarely used on its own.
    fn default() -> Self {
        Hotkey::Tap(Modifiers::OPT_RIGHT)
    }
}

/// The modifiers that may be tapped, by the names the settings file uses.
const TAPS: [(&str, Modifiers); 9] = [
    ("rightAlt", Modifiers::OPT_RIGHT),
    ("leftAlt", Modifiers::OPT_LEFT),
    ("rightCmd", Modifiers::CMD_RIGHT),
    ("leftCmd", Modifiers::CMD_LEFT),
    ("rightCtrl", Modifiers::CTRL_RIGHT),
    ("leftCtrl", Modifiers::CTRL_LEFT),
    ("rightShift", Modifiers::SHIFT_RIGHT),
    ("leftShift", Modifiers::SHIFT_LEFT),
    ("fn", Modifiers::FN),
];

/// Why a recorded hotkey cannot be used.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Unusable {
    /// A plain key would take over typing; it needs Command, Control, Option or Fn.
    NeedsModifier,
    /// Escape cancels a dictation.
    Escape,
    /// Mouse buttons are not keys.
    MouseButton,
    /// Only modifiers held together, which cannot be told from the start of a shortcut.
    ModifiersOnly,
    /// Copy, paste, switching apps: needed everywhere, every day.
    Everyday,
}

impl fmt::Display for Unusable {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Unusable::NeedsModifier => "needsModifier",
            Unusable::Escape => "escape",
            Unusable::MouseButton => "mouseButton",
            Unusable::ModifiersOnly => "modifiersOnly",
            Unusable::Everyday => "everyday",
        })
    }
}

/// With ⌘ (Ctrl elsewhere): copy, paste and the like. A combination is kept from every other app,
/// so taking one of these would take it away.
const EVERYDAY: [Key; 9] = [Key::A, Key::C, Key::F, Key::Q, Key::S, Key::V, Key::W, Key::X, Key::Z];

const REPORTED_WITH_FN: [Key; 9] = [
    Key::LeftArrow,
    Key::RightArrow,
    Key::UpArrow,
    Key::DownArrow,
    Key::Home,
    Key::End,
    Key::PageUp,
    Key::PageDown,
    Key::ForwardDelete,
];

impl Hotkey {
    /// The key for rewriting the selection until the user picks one: beside the dictation key, and
    /// as rarely used on its own. Right Command on a Mac; elsewhere Right Control, since a lone
    /// Windows key opens a menu.
    pub const REWRITE: Hotkey =
        Hotkey::Tap(if cfg!(target_os = "macos") { Modifiers::CMD_RIGHT } else { Modifiers::CTRL_RIGHT });

    pub(super) fn as_combo(self) -> Option<handy_keys::Hotkey> {
        match self {
            Hotkey::Combo(combo) => Some(combo),
            Hotkey::Tap(_) => None,
        }
    }

    /// A key combination as recorded: either side of a modifier counts, so Left ⌘ + Shift + K
    /// becomes ⌘⇧K.
    pub fn combo(modifiers: Modifiers, key: Key) -> Self {
        let mut either_side = modifiers & Modifiers::FN;
        for group in [Modifiers::CMD, Modifiers::CTRL, Modifiers::OPT, Modifiers::SHIFT] {
            if modifiers.intersects(group) {
                either_side |= group;
            }
        }
        Hotkey::Combo(handy_keys::Hotkey { modifiers: either_side, key: Some(key) })
    }

    /// Whether this can start dictation without getting in the way of typing.
    pub fn check(self) -> Result<(), Unusable> {
        let Hotkey::Combo(combo) = self else {
            return Ok(());
        };
        let Some(key) = combo.key else {
            return Err(Unusable::ModifiersOnly);
        };
        if key == Key::Escape {
            return Err(Unusable::Escape);
        }
        let name = key.to_string();
        if name.starts_with("Mouse") {
            return Err(Unusable::MouseButton);
        }
        let function_key = name.len() > 1 && name.starts_with('F') && name[1..].chars().all(|c| c.is_ascii_digit());
        let mut commanding = Modifiers::CMD | Modifiers::CTRL | Modifiers::OPT;
        // macOS reports Fn with these keys whether or not it is held.
        if !REPORTED_WITH_FN.contains(&key) {
            commanding |= Modifiers::FN;
        }
        if !combo.modifiers.intersects(commanding) && !function_key {
            return Err(Unusable::NeedsModifier);
        }
        let main = if cfg!(target_os = "macos") { Modifiers::CMD } else { Modifiers::CTRL };
        let switches_apps = key == Key::Tab && combo.modifiers.intersects(Modifiers::CMD | Modifiers::OPT);
        if (combo.modifiers == main && EVERYDAY.contains(&key)) || switches_apps {
            return Err(Unusable::Everyday);
        }
        Ok(())
    }
}

impl fmt::Display for Hotkey {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Hotkey::Tap(modifier) => {
                let name = TAPS.iter().find(|(_, bit)| bit == modifier).map_or("rightAlt", |(name, _)| name);
                f.write_str(name)
            }
            Hotkey::Combo(combo) => write!(f, "{combo}"),
        }
    }
}

impl FromStr for Hotkey {
    type Err = String;

    fn from_str(text: &str) -> Result<Self, String> {
        let text = text.trim();
        if let Some((_, bit)) = TAPS.iter().find(|(name, _)| *name == text) {
            return Ok(Hotkey::Tap(*bit));
        }
        let combo: handy_keys::Hotkey = text.parse().map_err(|e| format!("not a hotkey: {text} ({e})"))?;
        match combo.key {
            Some(key) => Ok(Hotkey::combo(combo.modifiers, key)),
            None => Err(format!("not a hotkey: {text} (no key)")),
        }
    }
}

impl Serialize for Hotkey {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.collect_str(self)
    }
}

impl<'de> Deserialize<'de> for Hotkey {
    /// A hotkey the settings file cannot use becomes the default, rather than losing every
    /// other setting with it.
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let text = String::deserialize(deserializer)?;
        Ok(text.parse().unwrap_or_else(|error| {
            log::warn!("{error}; using the default hotkey");
            Hotkey::default()
        }))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parsed(text: &str) -> Hotkey {
        text.parse().unwrap()
    }

    #[test]
    fn the_old_names_still_mean_their_keys() {
        assert_eq!(parsed("rightAlt"), Hotkey::Tap(Modifiers::OPT_RIGHT));
        assert_eq!(parsed("rightCtrl"), Hotkey::Tap(Modifiers::CTRL_RIGHT));
        assert_eq!(parsed("rightShift"), Hotkey::Tap(Modifiers::SHIFT_RIGHT));
        assert_eq!(Hotkey::default().to_string(), "rightAlt");
    }

    #[test]
    fn every_hotkey_reads_back_as_written() {
        for text in ["leftCmd", "rightCmd", "fn", "Shift+Cmd+Space", "Ctrl+Opt+D", "F5"] {
            assert_eq!(parsed(text).to_string(), text);
        }
        assert_eq!(serde_json::to_string(&parsed("Cmd+K")).unwrap(), "\"Cmd+K\"");
    }

    #[test]
    fn a_recorded_combo_works_on_either_side() {
        let left = Hotkey::combo(Modifiers::CMD_LEFT | Modifiers::SHIFT_RIGHT, Key::K);
        assert_eq!(left.to_string(), "Shift+Cmd+K");
        assert_eq!(parsed("CmdLeft+K"), parsed("Cmd+K"));
    }

    #[test]
    fn only_combos_that_leave_typing_alone_are_usable() {
        assert_eq!(parsed("Cmd+Shift+Space").check(), Ok(()));
        assert_eq!(parsed("F5").check(), Ok(()));
        assert_eq!(parsed("fn").check(), Ok(()));
        assert_eq!(parsed("Ctrl+Opt+C").check(), Ok(()));
        let copy = if cfg!(target_os = "macos") { "Cmd+C" } else { "Ctrl+C" };
        assert_eq!(parsed(copy).check(), Err(Unusable::Everyday));
        assert_eq!(parsed("Cmd+Tab").check(), Err(Unusable::Everyday));
        assert_eq!(parsed("Shift+A").check(), Err(Unusable::NeedsModifier));
        assert_eq!(parsed("Space").check(), Err(Unusable::NeedsModifier));
        assert_eq!(parsed("Cmd+Escape").check(), Err(Unusable::Escape));
        assert_eq!(Hotkey::combo(Modifiers::FN, Key::LeftArrow).check(), Err(Unusable::NeedsModifier));
        assert_eq!(Hotkey::combo(Modifiers::FN | Modifiers::CMD_LEFT, Key::LeftArrow).check(), Ok(()));
        assert_eq!(Hotkey::combo(Modifiers::CMD, Key::MouseLeft).check(), Err(Unusable::MouseButton));
    }

    #[test]
    fn an_unreadable_hotkey_in_the_settings_becomes_the_default() {
        let hotkey: Hotkey = serde_json::from_str("\"Cmd+Banana\"").unwrap();
        assert_eq!(hotkey, Hotkey::default());
        assert!("Cmd+Shift".parse::<Hotkey>().is_err());
    }
}
