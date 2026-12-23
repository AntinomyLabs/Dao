//! Which app and field are in front around a paste: whether the text may go in there, and giving
//! the front back to where the user is by then.

use std::sync::{Mutex, MutexGuard, PoisonError};
use std::thread;
use std::time::{Duration, Instant};

use super::{LOOK_EVERY, SETTLE, sys};
use crate::focus::{self, FocusTarget};

/// After asking for focus in the field again, it may take this long to get it.
const REFOCUS: Duration = Duration::from_millis(300);

/// The front, taken from where the user is for one paste somewhere else. Dropped, it goes back.
pub(super) struct Borrowed {
    /// Where the user is.
    from: FocusTarget,
    /// The app that has it for the paste.
    lent_to: u32,
}

/// Where the user is while the front is borrowed. Held only to read or write it.
fn elsewhere() -> MutexGuard<'static, Option<FocusTarget>> {
    static ELSEWHERE: Mutex<Option<FocusTarget>> = Mutex::new(None);
    ELSEWHERE.lock().unwrap_or_else(PoisonError::into_inner)
}

impl Borrowed {
    /// `None` when the user is in `target`'s app already, and `only_there`, in its very field.
    pub fn for_paste(target: &FocusTarget, only_there: bool) -> Option<Self> {
        let from = focus::focused_target().filter(|now| is_elsewhere(now, target, only_there))?;
        *elsewhere() = Some(from.clone());
        Some(Self { from, lent_to: target.pid })
    }
}

impl Drop for Borrowed {
    fn drop(&mut self) {
        // The user may have gone on to a third place by themselves.
        if focus::focused_target().is_none_or(|now| now.pid == self.lent_to) {
            if self.from.pid == self.lent_to {
                sys::refocus(&self.from);
                wait_for_focus(|now| now.is_same_field(&self.from));
            } else {
                sys::activate(&self.from);
                thread::sleep(SETTLE);
            }
        }
        *elsewhere() = None;
    }
}

fn is_elsewhere(now: &FocusTarget, target: &FocusTarget, only_there: bool) -> bool {
    target.pid != 0 && (now.pid != target.pid || (only_there && !now.is_same_field(target)))
}

/// Where the user is: [`focus::focused_target`], except for the moment a paste has borrowed the
/// front for another app or field. Then it is the field they were in, to which the front returns.
/// It never waits for the paste, which may be waiting for the thread that asks.
pub fn settled_focus() -> Option<FocusTarget> {
    settled(|| elsewhere().clone(), focus::focused_target)
}

fn settled(
    elsewhere: impl Fn() -> Option<FocusTarget>,
    focused: impl FnOnce() -> Option<FocusTarget>,
) -> Option<FocusTarget> {
    elsewhere().or_else(|| {
        let now = focused();
        // Borrowed while we were asking, so that may be the wrong app.
        elsewhere().or(now)
    })
}

/// The target's app is in front and a field there will take the paste.
///
/// Browsers and Electron editors often expose a new element for the same insertion point
/// after activation, so any editable field focused in the same app counts, unless the text may go
/// `only_there`. When the app reports no such field, the original one is asked to take focus back,
/// and must have it: it may belong to a tab or window that is no longer in front. A target that
/// had no editable field to begin with gets the paste whenever its app is in front.
pub(super) fn ready_to_paste(target: &FocusTarget, only_there: bool) -> bool {
    if target.pid == 0 {
        // The system could not tell which app had focus (Linux without accessibility);
        // paste into whatever has it, as the user expects.
        return true;
    }
    let Some(now) = focus::focused_target().filter(|now| now.pid == target.pid) else {
        return false;
    };
    if takes_paste(&now, target, only_there) {
        return true;
    }
    if target.editable && !focus::is_editable(target) {
        return false;
    }
    sys::refocus(target);
    wait_for_focus(|now| takes_paste(now, target, only_there))
}

/// With `now` focused, a paste meant for `target` ends up where it should.
fn takes_paste(now: &FocusTarget, target: &FocusTarget, only_there: bool) -> bool {
    if only_there {
        return now.is_same_field(target);
    }
    now.pid == target.pid && (now.editable || !target.editable)
}

/// Whether focus gets to where `is_there` wants it, after it was asked to.
fn wait_for_focus(is_there: impl Fn(&FocusTarget) -> bool) -> bool {
    let asked = Instant::now();
    loop {
        thread::sleep(LOOK_EVERY);
        if focus::focused_target().is_some_and(|now| is_there(&now)) {
            return true;
        }
        if asked.elapsed() >= REFOCUS {
            return false;
        }
    }
}

/// Fields are made up from elements that stand for whole apps: nobody is asked about them.
#[cfg(all(test, target_os = "macos"))]
mod tests {
    use super::*;
    use crate::focus::macos::{Handle, ax::Element};

    fn field(pid: u32, element: Option<u32>, editable: bool) -> FocusTarget {
        let handle = Handle { element: element.map(Element::application) };
        FocusTarget { app_id: String::new(), app_name: None, pid, editable, handle }
    }

    #[test]
    fn any_field_of_the_app_takes_the_only_dictation() {
        let target = field(7, Some(1), true);
        assert!(takes_paste(&target, &target, false));
        // a browser's new element for the same insertion point
        assert!(takes_paste(&field(7, Some(2), true), &target, false));
        assert!(!takes_paste(&field(7, Some(2), false), &target, false), "a button");
        assert!(takes_paste(&field(7, Some(2), false), &field(7, None, false), false), "no field to begin with");
        assert!(!takes_paste(&field(8, Some(1), true), &target, false), "another app");
    }

    #[test]
    fn with_another_dictation_under_way_only_the_very_field_does() {
        let target = field(7, Some(1), true);
        assert!(takes_paste(&field(7, Some(1), true), &target, true));
        assert!(!takes_paste(&field(7, Some(2), true), &target, true), "the other chat");
        assert!(!takes_paste(&field(7, Some(2), false), &field(7, None, false), true));
        assert!(!takes_paste(&field(8, Some(1), true), &target, true), "another app");
        // an app that never says what has focus
        assert!(takes_paste(&field(7, None, false), &field(7, None, false), true));
    }

    #[test]
    fn the_front_is_borrowed_from_another_app_or_from_the_other_field() {
        let (here, there) = (field(7, Some(1), true), field(7, Some(2), true));
        assert!(!is_elsewhere(&there, &here, false));
        assert!(is_elsewhere(&there, &here, true));
        assert!(!is_elsewhere(&here, &here, true));
        assert!(is_elsewhere(&field(8, Some(2), true), &here, false));
        assert!(!is_elsewhere(&here, &field(0, None, false), false), "an unknown app is not brought forward");
    }

    #[test]
    fn while_the_front_is_borrowed_the_user_is_where_they_were() {
        let pid = |target: Option<FocusTarget>| target.map(|target| target.pid);
        let (user, pasting) = (field(8, Some(2), true), field(7, Some(1), true));
        assert_eq!(pid(settled(|| None, || Some(pasting.clone()))), Some(7), "nothing is borrowed");
        assert_eq!(pid(settled(|| Some(user.clone()), || panic!("needs no asking"))), Some(8));
        // the paste begins while the focused app is being asked
        let borrowed = std::cell::Cell::new(false);
        let elsewhere = || borrowed.get().then(|| user.clone());
        let focused = || {
            borrowed.set(true);
            Some(pasting.clone())
        };
        assert_eq!(pid(settled(elsewhere, focused)), Some(8));
    }
}
