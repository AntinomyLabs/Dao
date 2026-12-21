//! Watches the field after a dictation goes in. When the user replaces a misheard word with the
//! right one, the pair waits on the Dictionary page; taken, it is written right from then on.
//!
//! The field is read around the cursor once a second for up to 45 seconds, on this computer
//! only; password fields are never read. A new dictation ends the watch.

use std::sync::atomic::{AtomicU64, Ordering};
use std::thread;
use std::time::{Duration, Instant};

use dictation::learning::{self, Insertion};
use platform::focus::{self, FocusTarget, Reach};
use tauri::{AppHandle, Manager};

use crate::events;
use crate::state::AppState;

/// Enough of the field to hold a long dictation with room on both sides.
const REACH: Reach = Reach { before: 2_000, after: 2_000 };
const EVERY: Duration = Duration::from_secs(1);
const LONGEST: Duration = Duration::from_secs(45);
/// After the last change, this long without another means the user is done correcting.
const SETTLED: Duration = Duration::from_secs(8);
/// How long the pasted text may take to show up in the field.
const PASTE_WAIT: Duration = Duration::from_secs(2);

/// The current watch; a watch whose number is no longer this one stops.
static WATCH: AtomicU64 = AtomicU64::new(0);

/// Ends the watch under way, if any.
pub fn stop() {
    WATCH.fetch_add(1, Ordering::SeqCst);
}

/// Starts watching `target` for corrections of `inserted`, which was just pasted there.
pub fn watch(app: &AppHandle, target: FocusTarget, inserted: String) {
    let watch = WATCH.fetch_add(1, Ordering::SeqCst) + 1;
    let app = app.clone();
    thread::spawn(move || {
        let current = || WATCH.load(Ordering::SeqCst) == watch;
        let Some(insertion) = find(&target, &inserted, &current) else {
            return;
        };
        let Some(edited) = final_text(&target, &insertion, &current) else {
            return;
        };
        let found = learning::corrections(insertion.inserted(), &edited, platform::spelling::is_known_word);
        if found.is_empty() {
            return;
        }
        let state = app.state::<AppState>();
        let found: Vec<_> = {
            let dictionary = state.dictionary();
            found.into_iter().filter(|pair| !dictionary.knows(&pair.heard, &pair.written)).collect()
        };
        log::info!("learned {} correction(s) from an edit", found.len());
        let keep = state.settings().save_history;
        let mut suggestions = state.suggestions();
        if suggestions.add(&found, keep) {
            events::suggestions_changed(&app, &suggestions.pending());
        }
    });
}

/// Where the dictation landed, once the paste has shown up.
fn find(target: &FocusTarget, inserted: &str, current: &impl Fn() -> bool) -> Option<Insertion> {
    let started = Instant::now();
    while current() && started.elapsed() < PASTE_WAIT {
        thread::sleep(Duration::from_millis(200));
        let found = focus::text_around_cursor(target, REACH)
            .and_then(|(before, after)| Insertion::find(&before, &after, inserted));
        if found.is_some() {
            return found;
        }
    }
    None
}

/// The dictation as the user left it: the last version read the same twice in a row, so a word
/// half typed is never taken. `None` if it never changed.
fn final_text(target: &FocusTarget, insertion: &Insertion, current: &impl Fn() -> bool) -> Option<String> {
    let started = Instant::now();
    let mut last: Option<String> = None;
    let mut settled: Option<String> = None;
    let mut changed_at: Option<Instant> = None;
    while current() && started.elapsed() < LONGEST {
        thread::sleep(EVERY);
        let Some(now) =
            focus::text_around_cursor(target, REACH).and_then(|(before, after)| insertion.edited(&before, &after))
        else {
            continue;
        };
        // Sent, or thrown away: what is typed there next is not a correction of this.
        if now.is_empty() {
            break;
        }
        if last.as_deref() == Some(now.as_str()) {
            settled = Some(now.clone());
        } else if now != insertion.inserted() {
            changed_at = Some(Instant::now());
        }
        last = Some(now);
        if changed_at.is_some_and(|at| at.elapsed() >= SETTLED) && settled == last {
            break;
        }
    }
    changed_at?;
    settled.filter(|text| text != insertion.inserted())
}
