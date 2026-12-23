//! Which keys paste in which app.

use dictation::AppCategory;
use evdev::KeyCode;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Shortcut {
    CtrlV,
    /// In terminals, where Ctrl+V sends a control character to the shell.
    CtrlShiftV,
    /// In an app we know nothing about, which may be either: most terminals without accessibility
    /// (kitty, Alacritty, foot, WezTerm) and all Electron apps are among them. Everything takes
    /// this one, but terminals then paste what is selected and not what was copied, so the text has
    /// to be both.
    ShiftInsert,
}

impl Shortcut {
    /// `app_id` is empty when the system could not tell the app.
    pub fn of(app_id: &str) -> Self {
        if app_id.is_empty() {
            Self::ShiftInsert
        } else if AppCategory::from_app_id(app_id) == Some(AppCategory::Terminal) {
            Self::CtrlShiftV
        } else {
            Self::CtrlV
        }
    }

    pub fn keys(self) -> &'static [KeyCode] {
        match self {
            Self::CtrlV => &[KeyCode::KEY_LEFTCTRL, KeyCode::KEY_V],
            Self::CtrlShiftV => &[KeyCode::KEY_LEFTCTRL, KeyCode::KEY_LEFTSHIFT, KeyCode::KEY_V],
            Self::ShiftInsert => &[KeyCode::KEY_LEFTSHIFT, KeyCode::KEY_INSERT],
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn terminals_and_unknown_apps_get_their_own_shortcut() {
        for terminal in ["org.gnome.Terminal", "gnome-terminal-server", "org.gnome.Ptyxis", "xterm", "kitty"] {
            assert_eq!(Shortcut::of(terminal), Shortcut::CtrlShiftV, "{terminal}");
        }
        assert_eq!(Shortcut::of("org.gnome.TextEditor"), Shortcut::CtrlV);
        assert_eq!(Shortcut::of("an-app-nobody-knows"), Shortcut::CtrlV);
        assert_eq!(Shortcut::of(""), Shortcut::ShiftInsert);
    }
}
