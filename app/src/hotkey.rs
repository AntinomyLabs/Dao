//! Connects the global hotkeys to dictation and rewriting, and reconnects them when a setting
//! changes. While the user records a new one, they rest.

use std::sync::{Mutex, MutexGuard, PoisonError};
use std::time::Duration;

use platform::PlatformError;
use platform::hotkey::{Hotkey, HotkeyEvent};
use tauri::{AppHandle, Manager};

use crate::events;
use crate::state::AppState;

/// Listens for the hotkeys in the settings, in place of those before. Says so in the main window
/// when that is not possible.
pub fn listen(app: &AppHandle) {
    if let Err(error) = start(app) {
        // Usually a missing permission; the Permissions page explains and asks.
        log::warn!("hotkey not available: {error}");
        events::error(app, Some("hotkey"), &format!("The hotkey is not available yet: {error}"));
    }
}

pub fn start(app: &AppHandle) -> Result<(), PlatformError> {
    let state = app.state::<AppState>();
    let settings = state.settings();
    let dictate = settings.hotkey;
    let hotkeys: Vec<_> = std::iter::once(dictate).chain(settings.rewrite_hotkey).collect();
    // Stop the old listener first: two would both toggle on one tap.
    state.set_hotkey_listener(None);
    let key_app = app.clone();
    let on_event = move |event| {
        let dictations = &key_app.state::<AppState>().dictations;
        match event {
            HotkeyEvent::Tap(hotkey) if hotkey == dictate => dictations.toggle(),
            HotkeyEvent::Tap(_) => dictations.toggle_rewrite(),
            // Always passed on, since the microphone may be opening just now. With nothing under
            // way it does nothing here, and the app in front gets it either way.
            HotkeyEvent::Escape => dictations.cancel(),
        }
    };
    state.set_hotkey_listener(Some(platform::hotkey::listen(&hotkeys, on_event)?));
    Ok(())
}

/// Waits up to this long for the user to press the hotkey they want.
const RECORD_TIMEOUT: Duration = Duration::from_secs(10);

static RECORDING: Mutex<Recording> = Mutex::new(Recording { last: 0, current: None });

/// The next hotkey the user presses; `None` when they pressed Escape or nothing, or when
/// [`stop_recording`] or another recording ended this one. Blocks until then.
pub fn record(app: &AppHandle) -> Result<Option<Hotkey>, PlatformError> {
    let call = recording().begin();
    // the current hotkey must not start a dictation while the new one is pressed
    app.state::<AppState>().set_hotkey_listener(None);
    let recorded = platform::hotkey::record(RECORD_TIMEOUT, || recording().current == Some(call));
    // ended by another or stopped, a key that still came was not meant for this one
    let wanted = recording().end(call);
    if recording().current.is_none() {
        let _ = start(app); // if it cannot, the answer says why
    }
    if wanted { recorded } else { Ok(None) }
}

/// The user went elsewhere: the next keys they press are not meant for the setting.
pub fn stop_recording() {
    recording().current = None;
}

fn recording() -> MutexGuard<'static, Recording> {
    RECORDING.lock().unwrap_or_else(PoisonError::into_inner)
}

/// The calls of [`record`]. A new one ends the one before, so that one press is never the answer
/// to two of them.
#[derive(Default)]
struct Recording {
    /// The number of the last call.
    last: u64,
    /// The call that listens.
    current: Option<u64>,
}

impl Recording {
    fn begin(&mut self) -> u64 {
        self.last += 1;
        self.current = Some(self.last);
        self.last
    }

    /// Whether `call` was still the current one.
    fn end(&mut self, call: u64) -> bool {
        self.current.take_if(|current| *current == call).is_some()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_new_recording_ends_the_one_before() {
        let mut recording = Recording::default();
        let (first, second) = (recording.begin(), recording.begin());
        assert_eq!(recording.current, Some(second));
        assert!(!recording.end(first), "a key that still came is not its answer");
        assert_eq!(recording.current, Some(second), "and the hotkeys keep resting");
        assert!(recording.end(second));
        assert_eq!(recording.current, None);
    }
}
