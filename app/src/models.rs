//! On-device models for the Settings page: list, download with progress, delete.

use std::collections::HashMap;
use std::fs;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::thread;

use serde::Serialize;
use speech::local::{self, MODELS};
use tauri::{AppHandle, Manager};

use crate::events::{self, ModelDownload};
use crate::state::AppState;

/// A model as the UI shows it. Field names match `LocalModel` in ui/shared/api.ts.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ModelView {
    id: &'static str,
    name: &'static str,
    languages: &'static str,
    size_mb: u64,
    installed: bool,
    note: &'static str,
}

/// Downloads in progress, each with its cancel flag.
#[derive(Default)]
pub struct Downloads {
    active: Mutex<HashMap<&'static str, Arc<AtomicBool>>>,
}

pub fn list(state: &AppState) -> Vec<ModelView> {
    MODELS
        .iter()
        .map(|model| ModelView {
            id: model.id,
            name: model.name,
            languages: model.languages,
            size_mb: model.size_mb(),
            installed: local::installed_path(model, &state.dirs.models).is_some(),
            note: model.note,
        })
        .collect()
}

/// Starts downloading in the background; progress and the end arrive as events.
pub fn download(app: &AppHandle, id: &str) -> Result<(), String> {
    let model = local::find(id).ok_or_else(|| format!("unknown model {id}"))?;
    let state = app.state::<AppState>();
    let cancel = Arc::new(AtomicBool::new(false));
    {
        let mut active = state.downloads.active.lock().unwrap_or_else(|p| p.into_inner());
        if active.contains_key(model.id) {
            return Ok(());
        }
        active.insert(model.id, Arc::clone(&cancel));
    }
    let app = app.clone();
    thread::spawn(move || {
        let state = app.state::<AppState>();
        let progress = |received, total| {
            events::model_download(&app, ModelDownload { id: model.id, received, total, done: false, error: None });
        };
        let result = local::download(model, &state.dirs.models, &cancel, progress);
        state.downloads.active.lock().unwrap_or_else(|p| p.into_inner()).remove(model.id);
        let error = result.as_ref().err().map(ToString::to_string);
        events::model_download(
            &app,
            ModelDownload { id: model.id, received: 0, total: model.bytes, done: true, error },
        );
        if result.is_ok() {
            state.recognizers.preload(&state.settings(), &state.dirs.models);
        }
    });
    Ok(())
}

/// Stops a download of it if one is running, unloads it, and deletes the file.
pub fn delete(state: &AppState, id: &str) -> Result<(), String> {
    let model = local::find(id).ok_or_else(|| format!("unknown model {id}"))?;
    if let Some(cancel) = state.downloads.active.lock().unwrap_or_else(|p| p.into_inner()).get(model.id) {
        cancel.store(true, Ordering::Relaxed);
    }
    state.recognizers.forget_local();
    match local::installed_path(model, &state.dirs.models) {
        Some(path) => fs::remove_file(path).map_err(|e| e.to_string()),
        None => Ok(()),
    }
}
