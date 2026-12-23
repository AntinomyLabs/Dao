//! The hotkeys, heard while any app is in front: each a modifier tapped on its own, or a key
//! combination the user recorded (see `hotkey.rs`).
//!
//! Key events come from `handy-keys` on every system (an event tap on macOS, a low-level
//! keyboard hook on Windows, evdev on Linux); the rules for what counts as a tap are ours, in
//! `tap.rs`. A system only needs its own file here for something extra around a tap, like
//! Windows keeping a lone Alt or Windows key from opening menus, or macOS keeping keys to itself.

#[allow(clippy::module_inception)]
mod hotkey;
mod keys;
#[cfg(target_os = "macos")]
mod macos;
mod record;
mod tap;
#[cfg(target_os = "windows")]
mod windows;

use std::collections::HashSet;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, PoisonError};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use handy_keys::{KeyEvent, KeyboardListener};

use crate::PlatformError;
use crate::permissions::PermissionKind;
#[cfg(target_os = "macos")]
use macos::keys_counted;
use tap::{Debounce, KeyInput, TapDetector, UnheardKeys};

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

/// The combinations kept from the app in front.
type Kept = Arc<Mutex<HashSet<handy_keys::Hotkey>>>;

/// A running hotkey listener. Dropping it stops listening.
pub struct Listener {
    stop: Arc<AtomicBool>,
    kept: Kept,
    thread: Option<JoinHandle<()>>,
}

impl Drop for Listener {
    fn drop(&mut self) {
        // From here on it says nothing and keeps nothing from other apps.
        self.stop.store(true, Ordering::SeqCst);
        self.kept.lock().unwrap_or_else(PoisonError::into_inner).clear();
        // Dropped from its own callback, it just stops.
        if let Some(thread) = self.thread.take()
            && !ENDS_BY_ITSELF
            && thread.thread().id() != std::thread::current().id()
        {
            let _ = thread.join();
        }
    }
}

/// How often a listener thread checks whether it should stop. `handy-keys` can wait without end,
/// but not be woken from that. On macOS its own thread sleeps until a key is pressed, so ours
/// should as well; elsewhere it wakes this often anyway.
const POLL: Duration = if ENDS_BY_ITSELF { Duration::from_secs(60) } else { Duration::from_millis(100) };
/// On macOS a stopped listener is not waited for: it does nothing more, ends at the next key, and
/// is in nobody's way until then. On Linux it may hold the keyboards the next one needs.
const ENDS_BY_ITSELF: bool = cfg!(target_os = "macos");

/// Starts listening for `hotkeys`, no two the same, and for Escape in every app. `on_event` runs
/// on the listener's own thread, so keep it short (hand the work to another thread).
///
/// macOS needs the Accessibility permission, Linux read access to `/dev/input`; without it
/// this returns [`PlatformError::PermissionMissing`] and can be called again once granted.
pub fn listen(
    hotkeys: &[Hotkey],
    on_event: impl Fn(HotkeyEvent) + Send + Sync + 'static,
) -> Result<Listener, PlatformError> {
    let kept = Kept::default();
    let keys = listener_for(hotkeys, &kept)?;
    let watched = hotkeys.iter().copied().map(Watched::new).collect();
    let stop = Arc::new(AtomicBool::new(false));
    let thread = std::thread::Builder::new()
        .name("dao-hotkey".into())
        .spawn({
            let stop = Arc::clone(&stop);
            move || run(&keys, watched, &stop, on_event)
        })
        .map_err(|e| PlatformError::System(format!("cannot start the hotkey thread: {e}")))?;
    Ok(Listener { stop, kept, thread: Some(thread) })
}

/// A combination is kept from the app in front, so it does not also do something there. Where
/// that is not possible (Linux without `/dev/uinput`), it is only listened to.
fn listener_for(hotkeys: &[Hotkey], kept: &Kept) -> Result<KeyboardListener, PlatformError> {
    let combos: HashSet<_> = hotkeys.iter().filter_map(|hotkey| hotkey.as_combo()).collect();
    if !combos.is_empty() {
        *kept.lock().unwrap_or_else(PoisonError::into_inner) = combos;
        match KeyboardListener::new_with_blocking(Arc::clone(kept)) {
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
    unheard: UnheardKeys,
    combo_press: keys::ComboPress,
}

impl Watched {
    fn new(hotkey: Hotkey) -> Self {
        Self {
            hotkey,
            detector: TapDetector::default(),
            unheard: UnheardKeys::default(),
            combo_press: keys::ComboPress::default(),
        }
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
                let now = Instant::now();
                if self.unheard.came_before(input, now, keys_counted(trigger), crate::insert::pressed_keys_since) {
                    self.detector.handle(KeyInput::OtherKey, now);
                }
                self.detector.handle(input, now)
            }
        }?;
        Some(match heard {
            Heard::Tap => HotkeyEvent::Tap(self.hotkey),
            Heard::Escape => HotkeyEvent::Escape,
        })
    }
}

/// Only macOS keeps keys from us that it still counts.
#[cfg(not(target_os = "macos"))]
fn keys_counted(_trigger: handy_keys::Modifiers) -> Option<u32> {
    None
}

/// Shift, Ctrl, Alt or Super was down after the last event the listener heard.
#[cfg(target_os = "linux")]
static MODIFIER_HELD: AtomicBool = AtomicBool::new(false);

/// Only Linux has no other way to know.
#[cfg(target_os = "linux")]
pub(crate) fn is_modifier_held() -> bool {
    MODIFIER_HELD.load(Ordering::Relaxed)
}

fn run(keys: &KeyboardListener, mut watched: Vec<Watched>, stop: &AtomicBool, on_event: impl Fn(HotkeyEvent)) {
    let mut debounce = Debounce::default();
    while !stop.load(Ordering::SeqCst) {
        let event = match keys.recv_timeout(POLL) {
            // Stopped while waiting: this one is for the next listener.
            Ok(_) if stop.load(Ordering::SeqCst) => break,
            Ok(event) => event,
            Err(handy_keys::Error::Timeout) => continue,
            Err(e) => {
                log::warn!("hotkey listener stopped: {e}");
                break;
            }
        };
        #[cfg(target_os = "linux")]
        MODIFIER_HELD.store(!event.modifiers.is_empty(), Ordering::Relaxed);
        // Every one of them hears every event: a key that completes one spoils another. Escape
        // is the same to all, so the last answer stands for the rest.
        let heard = watched.iter_mut().filter_map(|one| one.hear(&event)).last();
        match heard {
            Some(HotkeyEvent::Tap(_)) if !debounce.allow(Instant::now()) => {}
            Some(event) => on_event(event),
            None => {}
        }
    }
    // From here on nobody would notice a key let go.
    #[cfg(target_os = "linux")]
    MODIFIER_HELD.store(false, Ordering::Relaxed);
}

/// How often recording a hotkey looks whether it should go on.
const LOOK_UP: Duration = Duration::from_millis(100);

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
        match keys.recv_timeout(left.min(LOOK_UP)) {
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
        match keys.recv_timeout(left.min(LOOK_UP)) {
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
