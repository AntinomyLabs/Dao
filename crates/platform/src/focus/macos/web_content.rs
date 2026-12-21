//! Electron apps (Claude, VS Code, Slack, Notion, …) show assistive apps only their window frame
//! until asked for more: the web content inside has no elements, so no field, cursor or text can
//! be read. Setting `AXManualAccessibility` on the app is Electron's switch for that. Native apps
//! refuse the attribute and nothing changes; Chrome and Safari build their tree when asked anyway.

use std::collections::HashMap;
use std::sync::{Mutex, PoisonError};
use std::thread;
use std::time::{Duration, Instant};

use super::ax::Element;

const MANUAL_ACCESSIBILITY: &str = "AXManualAccessibility";
/// Chromium builds the tree on another thread after the switch. The focused field is usually
/// there after this; waited once per app launch, before the dictation reads it.
const FIELD_READY: Duration = Duration::from_millis(120);
/// The rest of the window takes longer. The window is read while the user speaks, so this
/// wait is mostly hidden.
const WINDOW_READY: Duration = Duration::from_millis(900);

/// The processes already asked, with when the switch went on (`None`: the app refused it).
static ASKED: Mutex<Option<HashMap<u32, Option<Instant>>>> = Mutex::new(None);

/// Turns on the web content of app `pid` the first time it is seen. True when it was just turned
/// on: elements read before are from the empty tree, so read them again.
pub(super) fn turn_on(pid: u32) -> bool {
    let mut asked = ASKED.lock().unwrap_or_else(PoisonError::into_inner);
    let asked = asked.get_or_insert_with(HashMap::new);
    if asked.contains_key(&pid) {
        return false;
    }
    let on = Element::application(pid).set_flag(MANUAL_ACCESSIBILITY, true);
    asked.insert(pid, on.then(Instant::now));
    if !on {
        return false;
    }
    log::info!("turned on the web content of an Electron app");
    thread::sleep(FIELD_READY);
    true
}

/// Waits until a tree switched on moments ago is likely complete enough to read the window.
pub(super) fn wait_for_window(pid: u32) {
    let since = ASKED
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .as_ref()
        .and_then(|asked| asked.get(&pid).copied().flatten());
    if let Some(left) = since.and_then(|at| WINDOW_READY.checked_sub(at.elapsed())) {
        thread::sleep(left);
    }
}
