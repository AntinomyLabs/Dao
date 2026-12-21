//! Commands the UI calls. Names and argument names match ui/shared/api.ts. Anything that may
//! touch the network or a device runs off the main thread (`async` + `spawn_blocking`), so the
//! windows never freeze.

use std::collections::HashMap;

use serde::Serialize;
use serde_json::Value;
use tauri::async_runtime::spawn_blocking;
use tauri::{AppHandle, Manager, State};

use crate::keys::{self, KeyName};
use crate::session::Take;
use crate::settings::{RecognitionProvider, Settings};
use crate::state::AppState;
use crate::stores::{HistoryItem, Suggestion, Term};
use crate::{hotkey, models};
use platform::permissions::PermissionKind;

type Result<T> = std::result::Result<T, String>;

#[derive(Serialize)]
pub struct CheckResult {
    ok: bool,
    message: String,
}

impl From<std::result::Result<String, String>> for CheckResult {
    fn from(result: std::result::Result<String, String>) -> Self {
        match result {
            Ok(message) => Self { ok: true, message },
            Err(message) => Self { ok: false, message },
        }
    }
}

// ---------- settings ----------

#[tauri::command]
pub fn get_settings(state: State<'_, AppState>) -> Settings {
    state.settings()
}

#[tauri::command]
pub fn update_settings(app: AppHandle, state: State<'_, AppState>, patch: Value) -> Result<Settings> {
    // the settings file forgives a bad hotkey; a change from the window should not
    if let Some(hotkey) = patch.get("hotkey").and_then(Value::as_str) {
        let hotkey: platform::hotkey::Hotkey = hotkey.parse()?;
        hotkey.check().map_err(|why| why.to_string())?;
    }
    let before = state.settings();
    // The system has the last word on this one: if it refuses, nothing is saved.
    if let Some(on) = patch.get("launchAtLogin").and_then(Value::as_bool) {
        platform::login::set(on).map_err(|error| error.to_string())?;
    }
    let after = state.settings_file().update(&patch)?.clone();
    // Other windows (the capsule, a second page) keep their copy current.
    crate::events::settings_changed(&app, &after);
    if after.hotkey != before.hotkey {
        hotkey::listen(&app);
    }
    let recognizer_changed = (after.recognition, &after.local_model, after.language)
        != (before.recognition, &before.local_model, before.language);
    if recognizer_changed && matches!(after.recognition, RecognitionProvider::Local | RecognitionProvider::Apple) {
        let app = app.clone();
        std::thread::spawn(move || {
            let state = app.state::<AppState>();
            state.recognizers.preload(&state.settings(), &state.dirs.models);
        });
    }
    Ok(after)
}

/// Whether each place has a key to use: its own, or the other OpenRouter one (see
/// `Settings::openrouter_key` and `Settings::llm_key`).
#[tauri::command]
pub fn get_key_status(state: State<'_, AppState>) -> HashMap<KeyName, bool> {
    let settings = state.settings();
    let usable = |name| match name {
        KeyName::Openrouter => settings.openrouter_key(),
        KeyName::Llm => settings.llm_key(),
        KeyName::Openai => keys::get(name),
    };
    KeyName::ALL.into_iter().map(|name| (name, !usable(name).is_empty())).collect()
}

#[tauri::command]
pub fn set_key(name: KeyName, value: String) -> Result<()> {
    keys::set(name, &value)
}

#[tauri::command]
pub async fn check_language_model(app: AppHandle) -> CheckResult {
    let settings = app.state::<AppState>().settings();
    blocking(move || crate::checks::language_model(&settings)).await.into()
}

/// Waits up to this long for the user to press the hotkey they want.
const RECORD_TIMEOUT: std::time::Duration = std::time::Duration::from_secs(10);

/// Listens for the next hotkey the user presses and returns it as the settings write it, or
/// `None` when they pressed Escape or nothing. Refuses one that would get in the way of typing
/// with the reason's name (see `platform::hotkey::Unusable`). Does not save it.
#[tauri::command]
pub async fn record_hotkey(app: AppHandle) -> Result<Option<String>> {
    // the current hotkey must not start a dictation while the new one is pressed
    app.state::<AppState>().set_hotkey_listener(None);
    let recorded = blocking(|| platform::hotkey::record(RECORD_TIMEOUT).map_err(|e| e.to_string())).await;
    hotkey::listen(&app);
    match recorded? {
        Some(hotkey) => hotkey.check().map(|()| Some(hotkey.to_string())).map_err(|why| why.to_string()),
        None => Ok(None),
    }
}

/// The built-in cleanup prompt, to show and to go back to.
#[tauri::command]
pub fn get_default_prompt() -> &'static str {
    dictation::prompt::templates::DICTATE.trim()
}

#[tauri::command]
pub async fn check_recognition_key(provider: RecognitionProvider, app: AppHandle) -> CheckResult {
    let settings = app.state::<AppState>().settings();
    blocking(move || crate::checks::recognition_key(provider, &settings)).await.into()
}

// ---------- permissions ----------

#[tauri::command]
pub fn get_permissions() -> crate::permissions::Permissions {
    crate::permissions::current()
}

#[tauri::command]
pub fn request_permission(app: AppHandle, kind: PermissionKind) {
    platform::permissions::request(kind);
    // The answer comes later, often from System Settings: the watch reports it and starts the hotkey.
    crate::permissions::watch(&app);
}

// ---------- history and dictionary ----------

#[tauri::command]
pub fn get_history(state: State<'_, AppState>) -> Vec<HistoryItem> {
    state.history().items().to_vec()
}

#[tauri::command]
pub fn delete_history_item(state: State<'_, AppState>, id: String) {
    state.history().remove(&id);
}

#[tauri::command]
pub fn clear_history(state: State<'_, AppState>) {
    state.history().clear();
}

/// Recognizes a failed dictation again. Answers when it is done, however it went; the item
/// itself arrives as a 'dictation-done' event.
#[tauri::command]
pub async fn retry_dictation(app: AppHandle, id: String) -> Result<()> {
    blocking(move || {
        let state = app.state::<AppState>();
        let (item, audio) = state.history().failed(&id).ok_or("The recording is gone")?;
        let dictionary = state.dictionary().texts();
        state.dictations.retry(Take::from_history(&item, audio, &state.settings(), &dictionary));
        Ok(())
    })
    .await
}

#[tauri::command]
pub fn get_dictionary(state: State<'_, AppState>) -> Vec<Term> {
    state.dictionary().terms().to_vec()
}

/// Words the user corrected by hand, waiting to be taken into the dictionary.
#[tauri::command]
pub fn get_suggestions(state: State<'_, AppState>) -> Vec<Suggestion> {
    state.suggestions().pending()
}

/// Takes a suggestion into the dictionary; returns the dictionary.
#[tauri::command]
pub fn accept_suggestion(app: AppHandle, state: State<'_, AppState>, id: String) -> Vec<Term> {
    let taken = state.suggestions().take(&id);
    if let Some(suggestion) = taken {
        state.dictionary().learn(&suggestion.heard, &suggestion.written);
    }
    crate::events::suggestions_changed(&app, &state.suggestions().pending());
    state.dictionary().terms().to_vec()
}

#[tauri::command]
pub fn dismiss_suggestion(app: AppHandle, state: State<'_, AppState>, id: String) {
    state.suggestions().dismiss(&id);
    crate::events::suggestions_changed(&app, &state.suggestions().pending());
}

#[tauri::command]
pub fn add_term(state: State<'_, AppState>, text: String) -> Result<Term> {
    if text.trim().is_empty() {
        return Err("empty term".into());
    }
    Ok(state.dictionary().add(&text))
}

#[tauri::command]
pub fn remove_term(state: State<'_, AppState>, id: String) {
    state.dictionary().remove(&id);
}

// ---------- models and devices ----------

#[tauri::command]
pub fn list_models(state: State<'_, AppState>) -> Vec<models::ModelView> {
    models::list(&state)
}

#[tauri::command]
pub fn download_model(app: AppHandle, id: String) -> Result<()> {
    models::download(&app, &id)
}

#[tauri::command]
pub fn delete_model(state: State<'_, AppState>, id: String) -> Result<()> {
    models::delete(&state, &id)
}

#[tauri::command]
pub async fn list_input_devices() -> Vec<String> {
    spawn_blocking(speech::input_devices).await.unwrap_or_default()
}

#[derive(Serialize)]
pub struct AppInfo {
    version: String,
    platform: &'static str,
    /// The system's own recognizer is there (macOS 26 and later).
    apple_speech: bool,
}

#[tauri::command]
pub fn get_app_info(app: AppHandle) -> AppInfo {
    let platform = if cfg!(target_os = "macos") {
        "macos"
    } else if cfg!(windows) {
        "windows"
    } else {
        "linux"
    };
    AppInfo { version: app.package_info().version.to_string(), platform, apple_speech: speech::apple::available() }
}

/// The language model services, with their suggested models and notes.
#[tauri::command]
pub fn list_llm_providers() -> &'static [cloud::llm::Provider] {
    &cloud::llm::PROVIDERS
}

/// The models the chosen service offers now, from its own list (kept for six hours unless
/// `refresh`), with the ones to suggest. Asks the service only when Settings shows the list.
#[tauri::command]
pub async fn list_online_models(
    app: AppHandle,
    list_for: crate::catalogs::ListFor,
    refresh: bool,
) -> crate::catalogs::ModelList {
    let settings = app.state::<AppState>().settings();
    spawn_blocking(move || app.state::<AppState>().catalogs.get(&settings, list_for, refresh)).await.unwrap_or_default()
}

// ---------- dictation ----------

#[tauri::command]
pub fn toggle_dictation(state: State<'_, AppState>) {
    state.dictations.toggle();
}

#[tauri::command]
pub fn finish_dictation(state: State<'_, AppState>) {
    state.dictations.finish();
}

#[tauri::command]
pub fn cancel_dictation(state: State<'_, AppState>) {
    state.dictations.cancel();
}

/// The capsule's Undo or Retry button.
#[tauri::command]
pub fn take_back_dictation(state: State<'_, AppState>) {
    state.dictations.take_back();
}

/// The main window tells its language, which the tray menu follows.
#[tauri::command]
pub async fn set_interface_language(app: AppHandle, language: crate::tray::Language) {
    crate::tray::set_language(&app, language);
}

async fn blocking<T: Send + 'static>(
    work: impl FnOnce() -> std::result::Result<T, String> + Send + 'static,
) -> std::result::Result<T, String> {
    spawn_blocking(work).await.map_err(|e| e.to_string())?
}
