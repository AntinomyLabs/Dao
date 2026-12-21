//! Events sent to the UI. Names and payloads match `EventMap` in ui/shared/api.ts.

use serde::Serialize;
use tauri::{AppHandle, Emitter};

use crate::session::Message;
use crate::settings::Settings;
use crate::stores::HistoryItem;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Phase {
    Idle,
    Recording,
    Transcribing,
    Polishing,
    Inserting,
}

#[derive(Clone, Serialize)]
struct DictationState<'a> {
    phase: Phase,
    message: Option<&'a Message>,
}

#[derive(Clone, Serialize)]
struct Notice<'a> {
    kind: &'static str,
    text: &'a str,
}

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ModelDownload<'a> {
    pub id: &'a str,
    pub received: u64,
    pub total: u64,
    pub done: bool,
    pub error: Option<String>,
}

pub fn state(app: &AppHandle, phase: Phase, message: Option<&Message>) {
    emit(app, "dictation-state", DictationState { phase, message });
}

/// Only the capsule draws the level, so only it gets this 30-times-a-second event.
pub fn level(app: &AppHandle, level: f32) {
    if let Err(error) = app.emit_to("capsule", "dictation-level", level) {
        log::debug!("level not sent: {error}");
    }
}

pub fn done(app: &AppHandle, item: &HistoryItem) {
    emit(app, "dictation-done", item);
}

pub fn error(app: &AppHandle, text: &str) {
    emit(app, "notice", Notice { kind: "error", text });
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
