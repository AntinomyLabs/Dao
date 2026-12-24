//! Putting text into the field the user was typing in: copy it to the clipboard, press the
//! paste shortcut, and put back what the clipboard held before.
//!
//! Ported from ElegantWhisper's `TextInjector`. The steps and their order are the same on
//! every system and live here; each system's module supplies the pieces:
//!
//! - `save_clipboard() -> Option<SavedClipboard>` (every format it holds; `None` when that
//!   cannot be read, and then it is not put back either), `SavedClipboard::is_current` (nothing
//!   was copied since) and `SavedClipboard::restore`
//! - `put_text(&str, Purpose) -> Result<Mark, String>` and `holds(&Mark) -> bool` (the clipboard
//!   still holds our text, so restoring will not overwrite something the user copied meanwhile)
//! - `activate(&FocusTarget)` brings the target's app or window to the front, and waits until it
//!   is there where that takes a while (macOS)
//! - `refocus(&FocusTarget)` gives the target's element keyboard focus again
//! - `InputSwitch::to_plain()` / `is_switched()` / `restore()` (macOS leaves CJK input methods for the paste)
//! - `press_paste(&FocusTarget) -> Result<(), String>`
//! - `is_modifier_held() -> bool`: the user holds a key that would make another shortcut of the paste
//!   (never on macOS, where each key we press says which modifiers count)
//! - `may_lose_keys(&FocusTarget) -> bool`: the shortcut may not arrive, without anyone saying so
//! - `copy_selection() -> Option<String>`: what the app in front copies, where asking is safe
//! - `can_wait_here() -> bool`: this thread may wait for a pending restore (on macOS the
//!   restore runs on the main thread, so the main thread must not wait for it)

mod front;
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
pub use front::settled_focus;
use front::{Borrowed, ready_to_paste};
pub use selection::{NoSelection, Selection, replace_selection, selection};

/// How an insertion ended.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum InsertOutcome {
    /// The paste shortcut was sent to the field.
    Inserted,
    /// The paste shortcut was sent, but what has focus does not look like a text field, or may not
    /// get the shortcut, so the text also stays on the clipboard.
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
/// A key held longer than this is held for something else than the next tap of the hotkey.
const LETS_GO: Duration = Duration::from_millis(1_000);
/// The app has taken the shortcut out of the input method's reach by then.
const KEYS_TAKEN: Duration = Duration::from_millis(150);
/// Apps read the clipboard after the paste shortcut, some of them lazily. Restoring sooner
/// would paste the old clipboard instead of the text. Where the field can be read, the text
/// showing up in it says when. Where it cannot, the slow apps are, so all get this long.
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
    pressed_keys_since(Instant::now())
}

/// Some keys pressed since `moment`, or passing the listener then, may have been our own.
pub(crate) fn pressed_keys_since(moment: Instant) -> bool {
    let at = *PRESSED_AT.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
    at.is_some_and(|at| at + OWN_KEYS > moment)
}

/// To be called right before pressing any.
fn will_press_keys() {
    *PRESSED_AT.lock().unwrap_or_else(|poisoned| poisoned.into_inner()) = Some(Instant::now());
}

/// Inserts `text` into `target`'s field by pasting it, then restores the clipboard in the
/// background. Blocks for about 0.2 s, and up to 2 s for an app that is slow to come forward;
/// call it off the UI thread.
///
/// Pass the field focused now if it is editable, else the one focused when dictation started.
/// With `keep_without_field`, text that has no field to go to stays on the clipboard: when there
/// is no target, and when the target is not a text field as far as the system can tell. The
/// latter still gets the paste while its app is in front, since some fields do not say so.
///
/// `only_there`: another dictation was under way meanwhile, so what has focus now may be meant for
/// that one. The text then goes into `target`'s very field, or stays on the clipboard.
pub fn insert_text(
    text: &str,
    target: Option<&FocusTarget>,
    keep_without_field: bool,
    only_there: bool,
) -> InsertOutcome {
    let turn = my_turn();
    // 道's own windows take a paste only into a real text field.
    let target = target.filter(|target| !target.is_own_app() || focus::is_editable(target));
    let Some(target) = target else {
        if !keep_without_field {
            return InsertOutcome::Failed("no text field to insert into".into());
        }
        return leave(text);
    };
    paste(turn, text, target, keep_without_field, only_there, &|| ready_to_paste(target, only_there))
}

/// Copies `text` for the user to paste, once an insertion under way has put the clipboard back.
/// May take a second; call it off the UI thread.
pub fn copy_text(text: &str) -> Result<(), String> {
    let _turn = my_turn();
    sys::put_text(text, Purpose::Keep).map(drop)
}

/// Pastes `text` in `target`'s app if `is_ready` says so once that app is in front; else leaves
/// it on the clipboard. See [`insert_text`] for `only_there`.
fn paste(
    mut turn: MutexGuard<'_, Restore>,
    text: &str,
    target: &FocusTarget,
    keep_without_field: bool,
    only_there: bool,
    is_ready: &dyn Fn() -> bool,
) -> InsertOutcome {
    // Every format the clipboard holds (rich text, images, files), not just plain text.
    let mut saved = sys::save_clipboard();
    // The user may be in another app by now: borrow the front for the paste, then give it back.
    let borrowed = Borrowed::for_paste(target, only_there);
    sys::activate(target);
    let input = sys::InputSwitch::to_plain();
    // Nothing to wait for with the app in front already and the input method as it was.
    if borrowed.is_some() || input.is_switched() || !cfg!(target_os = "macos") {
        thread::sleep(SETTLE);
    }

    if !is_ready() {
        input.restore();
        drop(borrowed);
        log::info!("insert: focus or selection moved before the paste; text left on the clipboard");
        return leave(text);
    }
    // The user may have copied something in all that time.
    if saved.as_ref().is_some_and(|saved| !saved.is_current()) {
        saved = sys::save_clipboard();
    }
    let mark = match sys::put_text(text, Purpose::Paste) {
        Ok(mark) => mark,
        Err(e) => {
            input.restore();
            drop(borrowed);
            return InsertOutcome::Failed(e);
        }
    };
    let arrival = Arrival::before(target, text);
    // The user may be tapping for the next dictation. With Alt+Tab, they are off to another app.
    if sys::is_modifier_held() && !(is_let_go(sys::is_modifier_held) && is_ready()) {
        input.restore();
        drop(borrowed);
        log::info!("insert: keys were held at the paste; text left on the clipboard");
        return leave(text);
    }
    will_press_keys();
    if let Err(e) = sys::press_paste(target) {
        input.restore();
        drop(borrowed);
        log::warn!("insert: paste shortcut not sent: {e}");
        return leave(text);
    }
    let pasted = Instant::now();

    let unsure = keep_without_field && (is_surely_no_field(target) || sys::may_lose_keys(target));
    let kept = unsure.then(|| text.to_owned());
    let restore = thread::Builder::new().name("dao-clipboard-restore".into()).spawn(move || {
        thread::sleep(KEYS_TAKEN);
        input.restore();
        drop(borrowed);
        arrival.wait(pasted);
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

/// Waits until the user holds no key any more, and what they did with it has happened. False when
/// that takes too long.
fn is_let_go(is_held: impl Fn() -> bool) -> bool {
    let asked = Instant::now();
    while is_held() {
        if asked.elapsed() >= LETS_GO {
            return false;
        }
        thread::sleep(Duration::from_millis(10));
    }
    thread::sleep(SETTLE);
    true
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

    /// Waits until the app has surely read the clipboard, after the shortcut was `pasted`.
    fn wait(self, pasted: Instant) {
        let Some(target) = self.seen_in else {
            return thread::sleep(RESTORE_AT_LAST.saturating_sub(pasted.elapsed()));
        };
        while pasted.elapsed() < RESTORE_AT_LAST {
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
    fn a_field_that_cannot_be_read_gets_as_long_as_a_slow_one() {
        let long_ago = Instant::now().checked_sub(RESTORE_AT_LAST - Duration::from_millis(100)).unwrap();
        let arrival = Arrival { seen_in: None, ending: String::new() };
        let started = Instant::now();
        arrival.wait(long_ago);
        assert!(started.elapsed() >= Duration::from_millis(90), "restored too soon");
        assert!(started.elapsed() < RESTORE_AT_LAST, "waited for what was over already");
    }

    #[test]
    fn the_paste_waits_for_a_tap_to_end_but_not_for_a_key_that_stays_down() {
        let started = Instant::now();
        assert!(is_let_go(|| started.elapsed() < Duration::from_millis(120)));
        assert!(started.elapsed() >= Duration::from_millis(120));
        assert!(!is_let_go(|| true));
        assert!(started.elapsed() < LETS_GO * 2);
    }

    #[test]
    fn the_text_is_known_by_its_ending_whatever_the_field_does_to_spaces() {
        let ending = ending("先跑一遍 cargo test，\n再把结果发给我。");
        assert_eq!(ending, "est，再把结果发给我。");
        assert!(ends_with("你好。先跑一遍 cargo test， 再把结果发给我。\n", &ending));
        assert!(!ends_with("你好。先跑一遍 cargo test", &ending));
    }
}
