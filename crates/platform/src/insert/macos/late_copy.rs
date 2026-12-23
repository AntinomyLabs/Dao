//! A copy that comes after we stopped waiting for it: a busy app answers our Cmd+C when it gets
//! to it, and would then replace what the clipboard holds for good. So the clipboard is watched
//! a while longer, and what belongs there put back once.
//!
//! What belongs there is what it held when we asked, or what we have put there since. A copy the
//! user made looks the same, but takes a key or a click; after one, nothing is put back any more.
//!
//! The state is only ever touched on the main thread, like the pasteboard itself.

use std::cell::RefCell;
use std::thread;
use std::time::{Duration, Instant};

use dispatch2::run_on_main;
use objc2_app_kit::NSPasteboard;
use objc2_core_graphics::{CGEventSource, CGEventSourceStateID, CGEventType};

use super::clipboard::{SavedClipboard, save};

/// An app that has not answered by then has most likely nothing to copy.
const WATCH: Duration = Duration::from_secs(3);
const LOOK_EVERY: Duration = Duration::from_millis(50);

thread_local! {
    /// The main thread's.
    static AWAITED: RefCell<Option<LateCopy>> = const { RefCell::new(None) };
}

struct LateCopy {
    belongs: SavedClipboard,
    /// How many keys and clicks the system had counted when that was put there.
    hands: u32,
    until: Instant,
}

/// Puts `belongs`, what the clipboard holds now, back there if the copy comes after all.
pub(super) fn expect(belongs: SavedClipboard) {
    run_on_main(move |_| {
        let until = Instant::now() + WATCH;
        AWAITED.set(Some(LateCopy { belongs, hands: hands(), until }));
    });
    let watching = thread::Builder::new().name("dao-late-copy".into()).spawn(|| {
        while run_on_main(|_| look(&NSPasteboard::generalPasteboard())) {
            thread::sleep(LOOK_EVERY);
        }
    });
    if let Err(error) = watching {
        log::warn!("insert: a late copy will not be undone: {error}");
    }
}

/// Stops watching. True if a copy was still awaited.
pub(super) fn stop() -> bool {
    run_on_main(|_| AWAITED.take().is_some())
}

/// We have just put something else on the clipboard; that is what belongs there now. On the main
/// thread.
pub(super) fn wrote(board: &NSPasteboard) {
    if let Some(late) = AWAITED.take() {
        AWAITED.set(save(board).map(|belongs| LateCopy { belongs, hands: hands(), ..late }));
    }
}

/// True as long as there is something to wait for.
fn look(board: &NSPasteboard) -> bool {
    let Some(mut late) = AWAITED.take() else { return false };
    let goes_on = late.look(board, hands(), crate::insert::is_pressing_keys());
    if goes_on {
        AWAITED.set(Some(late));
    }
    goes_on
}

impl LateCopy {
    /// `ours`: we are pressing keys ourselves just now.
    fn look(&mut self, board: &NSPasteboard, hands: u32, ours: bool) -> bool {
        if ours {
            self.hands = hands;
        }
        let is_users = self.hands != hands;
        if board.changeCount() == self.belongs.change_count {
            return !is_users && Instant::now() < self.until;
        }
        if !is_users {
            log::info!("insert: an app copied late; the clipboard is put back");
            self.belongs.restore_to(board);
        }
        false
    }
}

/// The keys and clicks the system has counted so far, one of which every copy by hand takes.
fn hands() -> u32 {
    [CGEventType::KeyDown, CGEventType::LeftMouseDown, CGEventType::RightMouseDown]
        .into_iter()
        .map(|kind| CGEventSource::counter_for_event_type(CGEventSourceStateID::HIDSystemState, kind))
        .fold(0, u32::wrapping_add)
}

#[cfg(test)]
mod tests {
    use super::super::clipboard::tests::{copy_text, private_board, text_on};
    use super::super::clipboard::{put, still_holds};
    use super::*;
    use crate::insert::Purpose;

    fn awaited(board: &NSPasteboard) -> LateCopy {
        LateCopy { belongs: save(board).unwrap(), hands: 7, until: Instant::now() + WATCH }
    }

    #[test]
    fn a_late_copy_is_undone_once() {
        let board = private_board();
        copy_text(&board, "the user's");
        let mut late = awaited(&board);
        assert!(late.look(&board, 7, false), "nothing came yet");
        copy_text(&board, "the selection");
        assert!(!late.look(&board, 7, false));
        assert_eq!(text_on(&board).as_deref(), Some("the user's"));
    }

    #[test]
    fn what_the_user_copies_meanwhile_stays() {
        let board = private_board();
        copy_text(&board, "old");
        let mut late = awaited(&board);
        copy_text(&board, "new");
        assert!(!late.look(&board, 8, false));
        assert_eq!(text_on(&board).as_deref(), Some("new"));

        // They have begun to do something, so a copy from here on may be theirs.
        assert!(!awaited(&board).look(&board, 8, false));
    }

    #[test]
    fn our_own_keys_are_not_the_users() {
        let board = private_board();
        copy_text(&board, "the user's");
        let mut late = awaited(&board);
        assert!(late.look(&board, 8, true));
        copy_text(&board, "the selection");
        assert!(!late.look(&board, 8, false));
        assert_eq!(text_on(&board).as_deref(), Some("the user's"));
    }

    #[test]
    fn what_we_have_put_there_since_is_what_belongs_there() {
        let board = private_board();
        copy_text(&board, "the user's");
        AWAITED.set(Some(awaited(&board)));
        let mark = put(&board, "the rewritten text", Purpose::Keep).unwrap();
        wrote(&board);
        copy_text(&board, "the selection");
        let mut late = AWAITED.take().expect("still awaited");
        assert!(!late.look(&board, late.hands, false));
        assert_eq!(text_on(&board).as_deref(), Some("the rewritten text"));
        assert!(still_holds(&board, &mark));
    }

    #[test]
    fn the_watch_ends() {
        let board = private_board();
        copy_text(&board, "the user's");
        let mut late = LateCopy { until: Instant::now(), ..awaited(&board) };
        assert!(!late.look(&board, 7, false));
    }
}
