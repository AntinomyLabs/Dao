//! Events sent to the UI. Names and payloads match `EventMap` in ui/shared/api.ts.

use serde::Serialize;
use tauri::{AppHandle, Emitter};

use crate::session::{Message, Why};
use crate::settings::Settings;
use crate::stores::HistoryItem;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Phase {
    Idle,
    Recording,
    Transcribing,
    /// The language model cleans up what was said.
    Polishing,
    /// The language model changes the selected text as told.
    Rewriting,
    Inserting,
}

/// What the windows show. Matches `DictationState` in ui/shared/api.ts.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct DictationState {
    pub phase: Phase,
    /// Recording what to do with the selected text, not a dictation.
    pub rewrites: bool,
    pub message: Option<Message>,
}

#[derive(Clone, Serialize)]
struct Notice<'a> {
    kind: &'static str,
    /// What it is about, for which the window has words; it shows `text` for any other.
    about: Option<&'static str>,
    text: &'a str,
}

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ModelDownload<'a> {
    pub id: &'a str,
    pub received: u64,
    pub total: u64,
    /// Over, one way or the other: `error` says which.
    pub done: bool,
    pub error: Option<Why>,
}

pub fn state(app: &AppHandle, state: &DictationState) {
    emit(app, "dictation-state", state);
}

/// Only the capsule draws the level, so only it gets this 30-times-a-second event.
pub fn level(app: &AppHandle, level: f32) {
    if let Err(error) = app.emit_to("capsule", "dictation-level", level) {
        log::debug!("level not sent: {error}");
    }
}

/// Not while the history is locked, which the tray's menu reads.
pub fn done(app: &AppHandle, item: &HistoryItem) {
    emit(app, "dictation-done", item);
    crate::tray::said(app, item);
}

pub fn language_changed(app: &AppHandle, language: &str) {
    emit(app, "language-changed", language);
}

/// Shows a page of the open main window, named as in `windows::show_main_on`.
pub fn open_page(app: &AppHandle, place: &str) {
    emit(app, "open-page", place);
}

pub fn error(app: &AppHandle, about: Option<&'static str>, text: &str) {
    emit(app, "notice", Notice { kind: "error", about, text });
}

pub fn model_download(app: &AppHandle, progress: ModelDownload<'_>) {
    emit(app, "model-download", progress);
}

pub fn settings_changed(app: &AppHandle, settings: &Settings) {
    emit(app, "settings-changed", settings);
}

pub fn suggestions_changed(app: &AppHandle, pending: &[crate::stores::Suggestion]) {
    emit(app, "suggestions-changed", pending);
}

pub fn permissions_changed(app: &AppHandle, permissions: &crate::permissions::Permissions) {
    emit(app, "permissions-changed", permissions);
}

fn emit(app: &AppHandle, event: &str, payload: impl Serialize + Clone) {
    if let Err(error) = app.emit(event, payload) {
        log::warn!("{event} not sent: {error}");
    }
}
