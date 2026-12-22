//! Putting text into the field the user was typing in: copy it to the clipboard, press the
//! paste shortcut, and put back what the clipboard held before.
//!
//! Ported from ElegantWhisper's `TextInjector`. The steps and their order are the same on
//! every system and live here; each system's module supplies the pieces:
//!
//! - `save_clipboard() -> Option<SavedClipboard>` (every format it holds; `None` when that
//!   cannot be read, and then it is not put back either) and `SavedClipboard::restore`
//! - `put_text(&str, Purpose) -> Result<Mark, String>` and `holds(&Mark) -> bool` (the clipboard
//!   still holds our text, so restoring will not overwrite something the user copied meanwhile)
//! - `activate(&FocusTarget)` brings the target's app or window to the front
//! - `refocus(&FocusTarget)` gives the target's element keyboard focus again
//! - `InputSwitch::to_plain()` / `is_switched()` / `restore()` (macOS leaves CJK input methods for the paste)
//! - `press_paste(&FocusTarget) -> Result<(), String>`
//! - `copy_selection() -> Option<String>`: what the app in front copies, where asking is safe
//! - `can_wait_here() -> bool`: this thread may wait for a pending restore (on macOS the
//!   restore runs on the main thread, so the main thread must not wait for it)

#[cfg(target_os = "linux")]
mod linux;
#[cfg(target_os = "macos")]
mod macos;
mod selection;
#[cfg(target_os = "windows")]
mod windows;

#[cfg(target_os = "linux")]
use linux as sys;
#[cfg(target_os = "macos")]
use macos as sys;
#[cfg(target_os = "windows")]
use windows as sys;

use std::sync::{Mutex, MutexGuard};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use crate::focus::{self, FocusTarget, Reach};
pub use selection::{NoSelection, Selection, replace_selection, selection};

/// How an insertion ended.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum InsertOutcome {
    /// The paste shortcut was sent to the field.
    Inserted,
    /// The paste shortcut was sent, but what has focus does not look like a text field, so the
    /// text also stays on the clipboard.
    Unsure,
    /// The text is on the clipboard for the user to paste: there was no field to paste into,
    /// or the field changed before the paste.
    LeftOnClipboard,
    /// Nothing happened; the reason is for logs and the capsule.
    Failed(String),
}

/// What text is put on the clipboard for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Purpose {
    /// To be pasted by us in a moment, and gone after: clipboard histories should not list it.
    Paste,
    /// For the user to paste.
    Keep,
}

/// After bringing the target forward or changing the input method, wait this long before
/// checking focus and pasting.
const SETTLE: Duration = Duration::from_millis(150);
/// After asking for focus in the field again, it may take this long to get it.
const REFOCUS: Duration = Duration::from_millis(300);
/// The app has taken the shortcut out of the input method's reach by then.
const KEYS_TAKEN: Duration = Duration::from_millis(150);
/// Apps read the clipboard after the paste shortcut, some of them lazily. Restoring sooner
/// would paste the old clipboard instead of the text. Where the field can be read, the text
/// showing up in it says when; a busy app then gets longer, and a quick one less.
const RESTORE_AFTER: Duration = Duration::from_millis(700);
const RESTORE_AT_LAST: Duration = Duration::from_millis(1_500);
const LOOK_EVERY: Duration = Duration::from_millis(50);

/// The clipboard being put back after an insertion.
type Restore = Option<JoinHandle<()>>;

/// One use of the clipboard at a time, each after the previous one's restore.
fn my_turn() -> MutexGuard<'static, Restore> {
    static TURN: Mutex<Restore> = Mutex::new(None);
    let mut pending = TURN.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
    if let Some(restore) = pending.take()
        && sys::can_wait_here()
    {
        let _ = restore.join();
    }
    pending
}

/// Our own copy and paste keys pass the hotkeys' listener within this time.
const OWN_KEYS: Duration = Duration::from_millis(100);
static PRESSED_AT: Mutex<Option<Instant>> = Mutex::new(None);

/// The key events of this moment are most likely our own copy or paste shortcut.
pub(crate) fn is_pressing_keys() -> bool {
    let at = *PRESSED_AT.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
    at.is_some_and(|at| at.elapsed() < OWN_KEYS)
}

/// To be called right before pressing any.
fn will_press_keys() {
    *PRESSED_AT.lock().unwrap_or_else(|poisoned| poisoned.into_inner()) = Some(Instant::now());
}

/// Inserts `text` into `target`'s field by pasting it, then restores the clipboard in the
/// background. Blocks for about 0.2 s; call it off the UI thread.
///
/// Pass the field focused now if it is editable, else the one focused when dictation started.
/// With `keep_without_field`, text that has no field to go to stays on the clipboard: when there
/// is no target, and when the target is not a text field as far as the system can tell. The
/// latter still gets the paste while its app is in front, since some fields do not say so.
pub fn insert_text(text: &str, target: Option<&FocusTarget>, keep_without_field: bool) -> InsertOutcome {
    let turn = my_turn();
    // 道's own windows take a paste only into a real text field.
    let target = target.filter(|target| !target.is_own_app() || focus::is_editable(target));
    let Some(target) = target else {
        if !keep_without_field {
            return InsertOutcome::Failed("no text field to insert into".into());
        }
        return leave(text);
    };
    paste(turn, text, target, keep_without_field, &|| ready_to_paste(target))
}

/// Pastes `text` in `target`'s app if `is_ready` says so once that app is in front; else leaves
/// it on the clipboard.
fn paste(
    mut turn: MutexGuard<'_, Restore>,
    text: &str,
    target: &FocusTarget,
    keep_without_field: bool,
    is_ready: &dyn Fn() -> bool,
) -> InsertOutcome {
    // Every format the clipboard holds (rich text, images, files), not just plain text.
    let saved = sys::save_clipboard();
    // The user may be in another app by now: borrow the front for the paste, then give it back.
    let elsewhere = focus::focused_target().filter(|now| now.pid != target.pid && target.pid != 0);
    sys::activate(target);
    let input = sys::InputSwitch::to_plain();
    // Nothing to wait for with the app in front already and the input method as it was.
    if elsewhere.is_some() || input.is_switched() || !cfg!(target_os = "macos") {
        thread::sleep(SETTLE);
    }

    let go_back = move || {
        if let Some(there) = elsewhere {
            sys::activate(&there);
        }
    };
    if !is_ready() {
        input.restore();
        go_back();
        log::info!("insert: focus or selection moved before the paste; text left on the clipboard");
        return leave(text);
    }
    let mark = match sys::put_text(text, Purpose::Paste) {
        Ok(mark) => mark,
        Err(e) => {
            input.restore();
            go_back();
            return InsertOutcome::Failed(e);
        }
    };
    let arrival = Arrival::before(target, text);
    will_press_keys();
    if let Err(e) = sys::press_paste(target) {
        input.restore();
        go_back();
        log::warn!("insert: paste shortcut not sent: {e}");
        return leave(text);
    }

    let unsure = keep_without_field && is_surely_no_field(target);
    let kept = unsure.then(|| text.to_owned());
    let restore = thread::Builder::new().name("dao-clipboard-restore".into()).spawn(move || {
        thread::sleep(KEYS_TAKEN);
        input.restore();
        go_back();
        arrival.wait(KEYS_TAKEN);
        if !sys::holds(&mark) {
            return; // the user copied something meanwhile
        }
        match (kept, saved) {
            (Some(text), _) => drop(sys::put_text(&text, Purpose::Keep)),
            (None, Some(saved)) => saved.restore(),
            (None, None) => {}
        }
    });
    match restore {
        Ok(handle) => *turn = Some(handle),
        Err(e) => log::warn!("insert: clipboard will not be restored: {e}"),
    }
    if unsure { InsertOutcome::Unsure } else { InsertOutcome::Inserted }
}

/// Leaves the text on the clipboard for the user to paste.
fn leave(text: &str) -> InsertOutcome {
    match sys::put_text(text, Purpose::Keep) {
        Ok(_) => InsertOutcome::LeftOnClipboard,
        Err(e) => InsertOutcome::Failed(e),
    }
}

/// Something has focus, and it says it is not a text field: a list, a button, a page. An app
/// that says nothing at all gets the benefit of the doubt.
fn is_surely_no_field(target: &FocusTarget) -> bool {
    !target.editable
        && focus::focused_target().is_some_and(|now| now.pid == target.pid && !now.editable && now.has_element())
}

/// The target's app is in front and a field there will take the paste.
///
/// Browsers and Electron editors often expose a new element for the same insertion point
/// after activation, so any editable field focused in the same app counts. When the app
/// reports no focused field, the original one is asked to take focus back, and must have it: it
/// may belong to a tab or window that is no longer in front. A target that had no editable
/// field to begin with gets the paste whenever its app is in front.
fn ready_to_paste(target: &FocusTarget) -> bool {
    if target.pid == 0 {
        // The system could not tell which app had focus (Linux without accessibility);
        // paste into whatever has it, as the user expects.
        return true;
    }
    let focused = || focus::focused_target().filter(|now| now.pid == target.pid);
    let Some(now) = focused() else {
        return false;
    };
    if !target.editable || now.editable {
        return true;
    }
    if !focus::is_editable(target) {
        return false;
    }
    sys::refocus(target);
    let asked = Instant::now();
    loop {
        thread::sleep(LOOK_EVERY);
        if focused().is_some_and(|now| now.editable) {
            return true;
        }
        if asked.elapsed() >= REFOCUS {
            return false;
        }
    }
}

/// Tells when the pasted text has arrived in the field.
struct Arrival {
    /// `None` when the field cannot be read, or already ended like this before the paste.
    seen_in: Option<FocusTarget>,
    ending: String,
}

impl Arrival {
    fn before(target: &FocusTarget, text: &str) -> Self {
        let ending = ending(text);
        let before = focus::text_around_cursor(target, REACH).map(|(before, _)| before);
        let can_tell = !ending.is_empty() && before.is_some_and(|before| !ends_with(&before, &ending));
        Self { seen_in: can_tell.then(|| target.clone()), ending }
    }

    /// Waits until the app has surely read the clipboard; `waited` of that is over already.
    fn wait(self, waited: Duration) {
        let Some(target) = self.seen_in else {
            return thread::sleep(RESTORE_AFTER.saturating_sub(waited));
        };
        let started = Instant::now();
        while waited + started.elapsed() < RESTORE_AT_LAST {
            if focus::text_around_cursor(&target, REACH).is_some_and(|(before, _)| ends_with(&before, &self.ending)) {
                return;
            }
            thread::sleep(LOOK_EVERY);
        }
    }
}

const REACH: Reach = Reach { before: 80, after: 0 };
/// Enough of the text's end to tell it from what was there.
const ENDING: usize = 12;

/// The last characters of `text` without spaces and line breaks, which fields change.
fn ending(text: &str) -> String {
    let mut last: Vec<char> = text.chars().rev().filter(|c| !c.is_whitespace()).take(ENDING).collect();
    last.reverse();
    last.into_iter().collect()
}

fn ends_with(before: &str, ending: &str) -> bool {
    before.chars().filter(|c| !c.is_whitespace()).collect::<String>().ends_with(ending)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_text_is_known_by_its_ending_whatever_the_field_does_to_spaces() {
        let ending = ending("先跑一遍 cargo test，\n再把结果发给我。");
        assert_eq!(ending, "est，再把结果发给我。");
        assert!(ends_with("你好。先跑一遍 cargo test， 再把结果发给我。\n", &ending));
        assert!(!ends_with("你好。先跑一遍 cargo test", &ending));
    }
}
