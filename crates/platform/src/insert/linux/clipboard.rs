//! The clipboard through `arboard` (Wayland data-control where the compositor offers it, else
//! X11). Only text is saved and restored: Linux offers no general way to copy every format.
//! On Linux the app that copied must keep serving the clipboard, so one `Clipboard` lives for
//! the whole run.

use std::sync::{Mutex, PoisonError};

use arboard::Clipboard;

/// What the clipboard held, if it was text.
pub(in crate::insert) struct SavedClipboard {
    text: Option<String>,
}

/// The text we put on the clipboard. Linux has no change counter, so "still ours" means
/// "still this text".
pub(in crate::insert) struct Mark {
    text: String,
}

fn with_clipboard<R>(f: impl FnOnce(&mut Clipboard) -> R) -> Option<R> {
    static CLIPBOARD: Mutex<Option<Clipboard>> = Mutex::new(None);
    let mut slot = CLIPBOARD.lock().unwrap_or_else(PoisonError::into_inner);
    if slot.is_none() {
        *slot = Clipboard::new().map_err(|e| log::warn!("clipboard unavailable: {e}")).ok();
    }
    slot.as_mut().map(f)
}

pub(in crate::insert) fn save_clipboard() -> SavedClipboard {
    SavedClipboard { text: with_clipboard(|clipboard| clipboard.get_text().ok()).flatten() }
}

impl SavedClipboard {
    pub(in crate::insert) fn restore(self) {
        with_clipboard(|clipboard| match self.text {
            Some(text) => clipboard.set_text(text),
            None => clipboard.clear(),
        });
    }
}

pub(in crate::insert) fn put_text(text: &str) -> Result<Mark, String> {
    with_clipboard(|clipboard| clipboard.set_text(text))
        .ok_or("no clipboard")?
        .map_err(|e| format!("the clipboard refused the text: {e}"))?;
    Ok(Mark { text: text.to_owned() })
}

pub(in crate::insert) fn holds(mark: &Mark) -> bool {
    with_clipboard(|clipboard| clipboard.get_text().is_ok_and(|text| text == mark.text)).unwrap_or(false)
}
