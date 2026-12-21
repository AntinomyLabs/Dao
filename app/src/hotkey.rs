//! Connects the global hotkey to dictation, and reconnects it when the setting changes.

use platform::hotkey::HotkeyEvent;
use tauri::{AppHandle, Manager};

use crate::events;
use crate::state::AppState;

/// Listens for the hotkey in the settings, in place of the one before. Says so in the main window
/// when that is not possible.
pub fn listen(app: &AppHandle) {
    if let Err(error) = start(app) {
        // Usually a missing permission; the Permissions page explains and asks.
        log::warn!("hotkey not available: {error}");
        events::error(app, Some("hotkey"), &format!("The hotkey is not available yet: {error}"));
    }
}

pub fn start(app: &AppHandle) -> Result<(), platform::PlatformError> {
    let state = app.state::<AppState>();
    let hotkey = state.settings().hotkey;
    // Stop the old listener first: two would both toggle on one tap.
    state.set_hotkey_listener(None);
    let key_app = app.clone();
    let on_event = move |event| {
        let dictations = &key_app.state::<AppState>().dictations;
        match event {
            HotkeyEvent::Tap => dictations.toggle(),
            // Always passed on, since the microphone may be opening just now. With nothing under
            // way it does nothing here, and the app in front gets it either way.
            HotkeyEvent::Escape => dictations.cancel(),
        }
    };
    state.set_hotkey_listener(Some(platform::hotkey::listen_events(hotkey, on_event)?));
    Ok(())
}
