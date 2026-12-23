//! The app and field the user is typing in, and the text in and around it.
//!
//! Each system reads through its accessibility interface: AXUIElement on macOS, UI Automation
//! on Windows, AT-SPI on Linux. Every read is bounded in size and time, skips password
//! fields, and is never logged. Calls are blocking; make them off the UI thread.

#[cfg(any(target_os = "macos", target_os = "linux"))]
mod cursor;
mod walk;

// Crate-visible so `insert` can bring a target forward and focus it again.
#[cfg(target_os = "linux")]
pub(crate) mod linux;
#[cfg(target_os = "macos")]
pub(crate) mod macos;
#[cfg(target_os = "windows")]
pub(crate) mod windows;

#[cfg(target_os = "linux")]
use linux as sys;
#[cfg(target_os = "macos")]
use macos as sys;
#[cfg(target_os = "windows")]
use windows as sys;

use std::fmt;

/// The most selected text [`snapshot`] returns, in characters; a longer selection is skipped.
pub const SELECTED_LIMIT: usize = 2_000;
/// The most visible text [`snapshot`] returns, in characters; more on screen is skipped.
pub const VISIBLE_LIMIT: usize = 4_000;
/// How far [`text_around_cursor`] reads on each side of the cursor (or the selection), in
/// characters.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Reach {
    pub before: usize,
    pub after: usize,
}

/// What is read around the cursor for a language model. It is sent at most 400 and 120 characters
/// of that; with the rest, a secret at the edge is seen whole and taken out (`dictation::CursorText`).
pub const CURSOR_CONTEXT: Reach = Reach { before: 1_400, after: 1_120 };

/// The app and field that had keyboard focus when it was read. Cheap to clone, and can be
/// sent to and shared between threads.
#[derive(Clone)]
pub struct FocusTarget {
    /// Stable id of the app: the bundle id on macOS, the executable's file name on Windows,
    /// the desktop file id (else the process name) on Linux. Empty when the system cannot tell.
    pub app_id: String,
    /// The app's name as people know it, when the system can tell.
    pub app_name: Option<String>,
    /// The app's process id; 0 when unknown.
    pub pid: u32,
    /// The focused element took typed text when this was read. [`is_editable`] asks again.
    pub editable: bool,
    /// The focused element and whatever the system needs to find it again.
    pub(crate) handle: sys::Handle,
}

impl fmt::Debug for FocusTarget {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("FocusTarget")
            .field("app_id", &self.app_id)
            .field("pid", &self.pid)
            .field("editable", &self.editable)
            .finish()
    }
}

impl FocusTarget {
    /// The target belongs to this process (one of 道's own windows).
    pub fn is_own_app(&self) -> bool {
        self.pid == std::process::id()
    }

    /// Both are the same field of the same app, as far as the app tells its fields apart.
    pub(crate) fn is_same_field(&self, other: &FocusTarget) -> bool {
        self.pid == other.pid && sys::is_same_element(&self.handle, &other.handle)
    }

    /// The app said which of its elements has focus, whatever that is.
    pub(crate) fn has_element(&self) -> bool {
        self.handle.element.is_some()
    }
}

/// The text of the focused field the spelling pass may learn from.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct FocusedText {
    /// A password field: nothing was read.
    pub is_secure: bool,
    /// The selection, up to [`SELECTED_LIMIT`] characters; `None` when empty or longer.
    pub selected: Option<String>,
    /// The part of the field on screen, up to [`VISIBLE_LIMIT`]; `None` when unknown or longer.
    pub visible: Option<String>,
}

impl FocusedText {
    /// The selected and visible text, trimmed, without blanks or repeats; nothing for
    /// password fields. What the spelling pass learns words from.
    pub fn snippets(&self) -> Vec<String> {
        if self.is_secure {
            return Vec::new();
        }
        let mut snippets: Vec<String> = Vec::new();
        for text in [&self.selected, &self.visible].into_iter().flatten() {
            let text = text.trim();
            if !text.is_empty() && !snippets.iter().any(|kept| kept == text) {
                snippets.push(text.to_owned());
            }
        }
        snippets
    }
}

/// What is selected in a field, as far as the app says.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Selected {
    Text(String),
    Nothing,
    TooLong,
    /// A password field: nothing was read.
    Secure,
    /// The app does not say, or cannot be trusted to say all of it.
    Unknown,
}

impl Selected {
    fn of(text: String) -> Self {
        if text.trim().is_empty() { Self::Nothing } else { Self::Text(text) }
    }
}

/// Text read from the focused window.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct WindowRead {
    pub title: Option<String>,
    /// Each element's text, trimmed and clipped, in reading order.
    pub texts: Vec<String>,
    /// How many elements were looked at, for logs.
    pub visited: usize,
    /// A size or time limit cut the read short.
    pub stopped_early: bool,
}

/// The app and element with keyboard focus now, or `None` when no app has focus or the
/// system will not say (e.g. the Accessibility permission is missing on macOS).
///
/// When the focused element is a wrapper around a text field (common in web pages), the
/// field itself is taken.
pub fn focused_target() -> Option<FocusTarget> {
    sys::focused_target()
}

/// The selected and visible text of `target`'s field. Empty for password fields.
pub fn snapshot(target: &FocusTarget) -> FocusedText {
    sys::snapshot(target)
}

/// The whole selection in `target`'s field, up to `limit` characters.
pub(crate) fn selected(target: &FocusTarget, limit: usize) -> Selected {
    sys::selected(target, limit)
}

/// Raw text before and after the cursor in `target`'s field, as far as `reach` says,
/// selection excluded. `None` for password fields and fields that cannot say where the cursor
/// is. The caller trims and redacts.
pub fn text_around_cursor(target: &FocusTarget, reach: Reach) -> Option<(String, String)> {
    sys::text_around_cursor(target, reach)
}

/// Text from `target`'s window, read breadth-first within 2,500 elements, 60,000 characters
/// (4,000 per element), 40 levels and 0.3 s. Password fields, toolbars, menus and tab bars are
/// skipped.
///
/// An app may still be preparing its window for the first read (Electron on macOS). It is then
/// read again until it is all there, for as long as `keep_waiting` says so.
pub fn read_window(target: &FocusTarget, keep_waiting: &dyn Fn() -> bool) -> WindowRead {
    sys::read_window(target, keep_waiting)
}

/// Gets ready the windows of `apps`, ids that [`slow_apps`] gave in an earlier run: those of apps
/// running now, and of each as it comes to the front. Call it once, on the main thread.
pub fn prepare(apps: Vec<String>) {
    sys::prepare(apps);
}

/// The apps dictated into whose windows can be read only some seconds after they are first asked
/// (Electron on macOS), by app id.
pub fn slow_apps() -> Vec<String> {
    sys::slow_apps()
}

/// `target`'s element accepts typed text now: an enabled, writable text field that is not a
/// password field.
pub fn is_editable(target: &FocusTarget) -> bool {
    sys::is_editable(target)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn snippets_are_trimmed_and_not_repeated() {
        let text =
            FocusedText { is_secure: false, selected: Some("  useEffect ".into()), visible: Some("useEffect".into()) };
        assert_eq!(text.snippets(), ["useEffect"]);
        let blank = FocusedText { selected: Some(" \n".into()), ..FocusedText::default() };
        assert!(blank.snippets().is_empty());
    }

    #[test]
    fn password_fields_give_no_snippets() {
        let secure = FocusedText { is_secure: true, selected: Some("hunter2".into()), visible: None };
        assert!(secure.snippets().is_empty());
    }
}
