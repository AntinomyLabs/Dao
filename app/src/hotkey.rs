//! Connects the global hotkeys to dictation and rewriting, and reconnects them when a setting
//! changes.

use platform::hotkey::HotkeyEvent;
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

pub fn start(app: &AppHandle) -> Result<(), platform::PlatformError> {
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
