//! The hotkeys, heard while any app is in front: each a modifier tapped on its own, or a key
//! combination the user recorded (see `hotkey.rs`).
//!
//! Key events come from `handy-keys` on every system (an event tap on macOS, a low-level
//! keyboard hook on Windows, evdev on Linux); the rules for what counts as a tap are ours, in
//! `tap.rs`. A system only needs its own file here for something extra around a tap, like
//! Windows keeping a lone Alt or Windows key from opening menus.

#[allow(clippy::module_inception)]
mod hotkey;
mod keys;
mod record;
mod tap;
#[cfg(target_os = "windows")]
mod windows;

use std::collections::HashSet;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use handy_keys::{KeyEvent, KeyboardListener};

use crate::PlatformError;
use crate::permissions::PermissionKind;
use tap::{Debounce, KeyInput, TapDetector};

pub use hotkey::{Hotkey, Unusable};

/// What the listener heard.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HotkeyEvent {
    /// This hotkey was tapped on its own, or this combination pressed.
    Tap(Hotkey),
    /// Escape was pressed (in any app): cancel a dictation in progress, if there is one.
    Escape,
}

/// What a key event completes for one hotkey.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Heard {
    Tap,
    Escape,
}

/// A running hotkey listener. Dropping it stops listening.
pub struct Listener {
    stop: Arc<AtomicBool>,
    thread: Option<JoinHandle<()>>,
}

impl Drop for Listener {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
        // Returns within one poll interval. Dropped from its own callback, it just stops.
        if let Some(thread) = self.thread.take()
            && thread.thread().id() != std::thread::current().id()
        {
            let _ = thread.join();
        }
    }
}

/// How often the listener thread checks whether it should stop.
const POLL: Duration = Duration::from_millis(100);

/// Starts listening for `hotkeys`, no two the same, and for Escape in every app. `on_event` runs
/// on the listener's own thread, so keep it short (hand the work to another thread).
///
/// macOS needs the Accessibility permission, Linux read access to `/dev/input`; without it
/// this returns [`PlatformError::PermissionMissing`] and can be called again once granted.
pub fn listen(
    hotkeys: &[Hotkey],
    on_event: impl Fn(HotkeyEvent) + Send + Sync + 'static,
) -> Result<Listener, PlatformError> {
    let keys = listener_for(hotkeys)?;
    let watched = hotkeys.iter().copied().map(Watched::new).collect();
    let stop = Arc::new(AtomicBool::new(false));
    let thread = std::thread::Builder::new()
        .name("dao-hotkey".into())
        .spawn({
            let stop = Arc::clone(&stop);
            move || run(&keys, watched, &stop, on_event)
        })
        .map_err(|e| PlatformError::System(format!("cannot start the hotkey thread: {e}")))?;
    Ok(Listener { stop, thread: Some(thread) })
}

/// A combination is kept from the app in front, so it does not also do something there. Where
/// that is not possible (Linux without `/dev/uinput`), it is only listened to.
fn listener_for(hotkeys: &[Hotkey]) -> Result<KeyboardListener, PlatformError> {
    let combos: HashSet<_> = hotkeys.iter().filter_map(|hotkey| hotkey.as_combo()).collect();
    if !combos.is_empty() {
        match KeyboardListener::new_with_blocking(Arc::new(Mutex::new(combos))) {
            Ok(listener) => return Ok(listener),
            Err(error) => log::info!("the hotkey also reaches the app in front: {error}"),
        }
    }
    KeyboardListener::new().map_err(start_error)
}

/// One hotkey, and how far a press of it has come.
struct Watched {
    hotkey: Hotkey,
    detector: TapDetector,
    combo_press: keys::ComboPress,
}

impl Watched {
    fn new(hotkey: Hotkey) -> Self {
        Self { hotkey, detector: TapDetector::default(), combo_press: keys::ComboPress::default() }
    }

    fn hear(&mut self, event: &KeyEvent) -> Option<HotkeyEvent> {
        let heard = match self.hotkey {
            Hotkey::Combo(combo) => self.combo_press.handle(event, combo),
            Hotkey::Tap(trigger) => {
                let input = keys::classify(event, trigger)?;
                #[cfg(target_os = "windows")]
                if let KeyInput::Hotkey { down: true, .. } = input {
                    windows::on_hotkey_down(trigger);
                }
                // The text of an earlier dictation may go in just as the user taps for the next.
                if matches!(input, KeyInput::OtherKey | KeyInput::OtherModifier) && crate::insert::is_pressing_keys() {
                    return None;
                }
                self.detector.handle(input, Instant::now())
            }
        }?;
        Some(match heard {
            Heard::Tap => HotkeyEvent::Tap(self.hotkey),
            Heard::Escape => HotkeyEvent::Escape,
        })
    }
}

fn run(keys: &KeyboardListener, mut watched: Vec<Watched>, stop: &AtomicBool, on_event: impl Fn(HotkeyEvent)) {
    let mut debounce = Debounce::default();
    while !stop.load(Ordering::Relaxed) {
        let event = match keys.recv_timeout(POLL) {
            Ok(event) => event,
            Err(handy_keys::Error::Timeout) => continue,
            Err(e) => {
                log::warn!("hotkey listener stopped: {e}");
                break;
            }
        };
        // Every one of them hears every event: a key that completes one spoils another. Escape
        // is the same to all, so the last answer stands for the rest.
        let heard = watched.iter_mut().filter_map(|one| one.hear(&event)).last();
        match heard {
            Some(HotkeyEvent::Tap(_)) if !debounce.allow(Instant::now()) => {}
            Some(event) => on_event(event),
            None => {}
        }
    }
}

/// Waits for the user to press the hotkey they want (see `record.rs`), up to `timeout`.
/// `Ok(None)` when they pressed Escape or nothing, or `go_on` said to stop. Whatever listens for the current hotkey
/// should be stopped first, or pressing it would also start a dictation.
pub fn record(timeout: Duration, go_on: impl Fn() -> bool) -> Result<Option<Hotkey>, PlatformError> {
    let keys = KeyboardListener::new().map_err(start_error)?;
    let deadline = Instant::now() + timeout;
    let mut recording = record::Recording::default();
    while let Some(left) = deadline.checked_duration_since(Instant::now())
        && go_on()
    {
        match keys.recv_timeout(left.min(POLL)) {
            Ok(event) => {
                if let Some(done) = recording.feed(&event) {
                    if event.is_key_down {
                        wait_for_release(&keys, event.key);
                    }
                    return Ok(done);
                }
            }
            Err(handy_keys::Error::Timeout) => {}
            Err(error) => {
                return Err(PlatformError::System(format!("cannot read the keyboard: {error}")));
            }
        }
    }
    Ok(None)
}

/// The next listener would take a key that is still held, and repeating, for a new press of it.
fn wait_for_release(keys: &KeyboardListener, key: Option<handy_keys::Key>) {
    let deadline = Instant::now() + Duration::from_secs(2);
    while let Some(left) = deadline.checked_duration_since(Instant::now()) {
        match keys.recv_timeout(left.min(POLL)) {
            Ok(event) if event.key == key && !event.is_key_down => return,
            Ok(_) | Err(handy_keys::Error::Timeout) => {}
            Err(_) => return,
        }
    }
}

fn start_error(error: handy_keys::Error) -> PlatformError {
    if let handy_keys::Error::AccessibilityNotGranted = error {
        return PlatformError::PermissionMissing(PermissionKind::Accessibility);
    }
    if cfg!(target_os = "linux")
        && crate::permissions::check(PermissionKind::InputMonitoring) != crate::permissions::PermissionState::Granted
    {
        return PlatformError::PermissionMissing(PermissionKind::InputMonitoring);
    }
    PlatformError::System(format!("cannot listen for the hotkey: {error}"))
}
