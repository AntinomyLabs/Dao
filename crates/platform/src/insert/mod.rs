//! Putting text into the field the user was typing in: copy it to the clipboard, press the
//! paste shortcut, and put back what the clipboard held before.
//!
//! Ported from ElegantWhisper's `TextInjector`. The steps and their order are the same on
//! every system and live here; each system's module supplies the pieces:
//!
//! - `save_clipboard() -> SavedClipboard` (every format it holds) and `SavedClipboard::restore`
//! - `put_text(&str) -> Result<Mark, String>` and `holds(&Mark) -> bool` (the clipboard still
//!   holds our text, so restoring will not overwrite something the user copied meanwhile)
//! - `activate(&FocusTarget)` brings the target's app or window to the front
//! - `refocus(&FocusTarget)` gives the target's element keyboard focus again
//! - `InputSwitch::to_plain()` / `restore()` (macOS leaves CJK input methods for the paste)
//! - `press_paste(&FocusTarget) -> Result<(), String>`
//! - `can_wait_here() -> bool`: this thread may wait for a pending restore (on macOS the
//!   restore runs on the main thread, so the main thread must not wait for it)

#[cfg(target_os = "linux")]
mod linux;
#[cfg(target_os = "macos")]
mod macos;
#[cfg(target_os = "windows")]
mod windows;

#[cfg(target_os = "linux")]
use linux as sys;
#[cfg(target_os = "macos")]
use macos as sys;
#[cfg(target_os = "windows")]
use windows as sys;

use std::sync::Mutex;
use std::thread::{self, JoinHandle};
use std::time::Duration;

use crate::focus::{self, FocusTarget};

/// How an insertion ended.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum InsertOutcome {
    /// The paste shortcut was sent to the field.
    Inserted,
    /// The text is on the clipboard for the user to paste: there was no field to paste into,
    /// or the field changed before the paste.
    LeftOnClipboard,
    /// Nothing happened; the reason is for logs and the capsule.
    Failed(String),
}

/// After bringing the target forward, wait this long before checking focus and pasting.
const SETTLE: Duration = Duration::from_millis(150);
/// Apps read the clipboard after the paste shortcut, some of them lazily. Restoring sooner
/// would paste the old clipboard instead of the text.
const RESTORE_AFTER: Duration = Duration::from_millis(700);

/// One insertion at a time, each after the previous one's clipboard restore.
static TURN: Mutex<Option<JoinHandle<()>>> = Mutex::new(None);

/// Inserts `text` into `target`'s field by pasting it, then restores the clipboard in the
/// background. Blocks for about 0.2 s; call it off the UI thread.
///
/// Pass the field focused now if it is editable, else the one focused when dictation started.
/// A target without an editable element (an app that exposes none, like some Electron
/// editors) still gets the paste while its app is in front. With no target, the text is left
/// on the clipboard when `keep_on_clipboard_without_target` is set, else nothing happens.
pub fn insert_text(text: &str, target: Option<&FocusTarget>, keep_on_clipboard_without_target: bool) -> InsertOutcome {
    let mut pending = TURN.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
    if let Some(restore) = pending.take()
        && sys::can_wait_here()
    {
        let _ = restore.join();
    }

    // 道's own windows take a paste only into a real text field.
    let target = target.filter(|target| !target.is_own_app() || focus::is_editable(target));
    let Some(target) = target else {
        if !keep_on_clipboard_without_target {
            return InsertOutcome::Failed("no text field to insert into".into());
        }
        return match sys::put_text(text) {
            Ok(_) => InsertOutcome::LeftOnClipboard,
            Err(e) => InsertOutcome::Failed(e),
        };
    };

    // Every format the clipboard holds (rich text, images, files), not just plain text.
    let saved = sys::save_clipboard();
    let mark = match sys::put_text(text) {
        Ok(mark) => mark,
        Err(e) => return InsertOutcome::Failed(e),
    };
    sys::activate(target);
    let input = sys::InputSwitch::to_plain();
    thread::sleep(SETTLE);

    if !ready_to_paste(target) {
        input.restore();
        log::info!("insert: focus moved before the paste; text left on the clipboard");
        return InsertOutcome::LeftOnClipboard;
    }
    if let Err(e) = sys::press_paste(target) {
        input.restore();
        log::warn!("insert: paste shortcut not sent: {e}");
        return InsertOutcome::LeftOnClipboard;
    }

    let restore = thread::Builder::new().name("dao-clipboard-restore".into()).spawn(move || {
        thread::sleep(RESTORE_AFTER);
        if sys::holds(&mark) {
            saved.restore();
        }
        input.restore();
    });
    match restore {
        Ok(handle) => *pending = Some(handle),
        Err(e) => log::warn!("insert: clipboard will not be restored: {e}"),
    }
    InsertOutcome::Inserted
}

/// The target's app is in front and a field there will take the paste.
///
/// Browsers and Electron editors often expose a new element for the same insertion point
/// after activation, so any editable field focused in the same app counts. When the app
/// reports no focused field for a moment, the original one counts if it is still editable,
/// and gets focus back first. A target that had no editable field to begin with (an app that
/// exposes none) gets the paste whenever its app is in front.
fn ready_to_paste(target: &FocusTarget) -> bool {
    if target.pid == 0 {
        // The system could not tell which app had focus (Linux without accessibility);
        // paste into whatever has it, as the user expects.
        return true;
    }
    let Some(now) = focus::focused_target().filter(|now| now.pid == target.pid) else {
        return false;
    };
    if !target.editable || now.editable {
        return true;
    }
    if focus::is_editable(target) {
        sys::refocus(target);
        return true;
    }
    false
}
