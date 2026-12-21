//! Connects the global hotkey to dictation, and reconnects it when the setting changes.

use platform::hotkey::HotkeyEvent;
use tauri::{AppHandle, Manager};

use crate::events::{self, Phase};
use crate::state::AppState;

pub fn listen(app: &AppHandle) {
    let state = app.state::<AppState>();
    let hotkey = state.settings().hotkey;
    // Stop the old listener first: two would both toggle on one tap.
    state.set_hotkey_listener(None);
    let key_app = app.clone();
    let on_event = move |event| {
        let dictations = &key_app.state::<AppState>().dictations;
        match event {
            HotkeyEvent::Tap => dictations.toggle(),
            // Escape only matters while a dictation is under way; otherwise it is the other app's.
            HotkeyEvent::Escape if dictations.phase() != Phase::Idle => dictations.cancel(),
            HotkeyEvent::Escape => {}
        }
    };
    match platform::hotkey::listen_events(hotkey, on_event) {
        Ok(listener) => state.set_hotkey_listener(Some(listener)),
        // Usually a missing permission; the Permissions page explains and asks.
        Err(error) => {
            log::warn!("hotkey not available: {error}");
            events::error(app, &format!("The hotkey is not available yet: {error}"));
        }
    }
}
