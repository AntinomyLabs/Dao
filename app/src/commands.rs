//! Commands the UI calls. Names and argument names match ui/shared/api.ts. Anything that may
//! touch the network or a device runs off the main thread (`async` + `spawn_blocking`), so the
//! windows never freeze.

use std::collections::HashMap;

use serde::Serialize;
use serde_json::Value;
use tauri::async_runtime::spawn_blocking;
use tauri::{AppHandle, Manager, State};

use crate::events::DictationState;
use crate::keys::{self, KeyName};
use crate::session::{Take, Why};
use crate::settings::{RecognitionProvider, Settings};
use crate::state::AppState;
use crate::stores::{HistoryItem, Suggestion, Term};
use crate::{hotkey, models};
use platform::permissions::PermissionKind;

type Result<T> = std::result::Result<T, String>;

/// Field names match `CheckResult` in ui/shared/api.ts.
#[derive(Serialize)]
pub struct CheckResult {
    ok: bool,
    /// What came back, when there is something to show besides that it works.
    message: String,
    /// Why it does not work.
    why: Option<Why>,
}

impl From<std::result::Result<String, String>> for CheckResult {
    fn from(result: std::result::Result<String, String>) -> Self {
        match result {
            Ok(message) => Self { ok: true, message, why: None },
            Err(reason) => Self { ok: false, message: String::new(), why: Some(Why::of(&reason)) },
        }
    }
}

// ---------- settings ----------

#[tauri::command]
pub fn get_settings(state: State<'_, AppState>) -> Settings {
    state.settings()
}

#[tauri::command]
pub fn update_settings(app: AppHandle, patch: Value) -> Result<Settings> {
    change_settings(&app, &patch)
}

/// From the window or the tray's menu. What follows from the change is done here too.
pub fn change_settings(app: &AppHandle, patch: &Value) -> Result<Settings> {
    let state = app.state::<AppState>();
    // the settings file forgives a bad hotkey; a change from the window should not
    for hotkey in ["hotkey", "rewriteHotkey"].iter().filter_map(|name| patch.get(name)?.as_str()) {
        let hotkey: platform::hotkey::Hotkey = hotkey.parse()?;
        hotkey.check().map_err(|why| why.to_string())?;
    }
    let before = state.settings();
    // The system has the last word on this one: if it refuses, nothing is saved.
    if let Some(on) = patch.get("launchAtLogin").and_then(Value::as_bool) {
        platform::login::set(on).map_err(|error| error.to_string())?;
    }
    let after = state.settings_file().update(patch)?.clone();
    // Other windows (the capsule, a second page) keep their copy current.
    crate::events::settings_changed(app, &after);
    crate::tray::draw(app);
    if (after.hotkey, after.rewrite_hotkey) != (before.hotkey, before.rewrite_hotkey) {
        hotkey::listen(app);
    }
    let recognizer_changed = (after.recognition, &after.local_model, after.language)
        != (before.recognition, &before.local_model, before.language);
    if recognizer_changed {
        let app = app.clone();
        std::thread::spawn(move || {
            let state = app.state::<AppState>();
            state.recognizers.forget_unused(&state.settings());
            state.recognizers.preload(&state.settings(), &state.dirs.models);
        });
    }
    Ok(after)
}

/// Which key a place uses: its own, or the other OpenRouter one (see `Settings::openrouter_key`
/// and `Settings::llm_key`). Matches `KeyStatus` in ui/shared/api.ts.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub enum KeyStatus {
    Own,
    Shared,
    None,
}

/// Like every use of the keychain off the main thread: the system may ask the user first.
#[tauri::command]
pub async fn get_key_status(app: AppHandle) -> Result<HashMap<KeyName, KeyStatus>> {
    let settings = app.state::<AppState>().settings();
    blocking(move || Ok(key_status(&settings))).await
}

fn key_status(settings: &Settings) -> HashMap<KeyName, KeyStatus> {
    let usable = |name| match name {
        KeyName::Openrouter => settings.openrouter_key(),
        KeyName::Llm => settings.llm_key(),
        KeyName::Openai => settings.key(name),
    };
    let missing = |key: Result<String>| key.unwrap_or_default().is_empty();
    let status = |name| match (missing(settings.key(name)), missing(usable(name))) {
        (false, _) => KeyStatus::Own,
        (true, false) => KeyStatus::Shared,
        (true, true) => KeyStatus::None,
    };
    KeyName::ALL.into_iter().map(|name| (name, status(name))).collect()
}

#[tauri::command]
pub async fn set_key(app: AppHandle, name: KeyName, value: String) -> Result<()> {
    let settings = app.state::<AppState>().settings();
    blocking(move || keys::set(name, settings.llm_server(), &value)).await
}

#[tauri::command]
pub async fn check_language_model(app: AppHandle) -> CheckResult {
    let settings = app.state::<AppState>().settings();
    blocking(move || crate::checks::language_model(&settings)).await.into()
}

/// Listens for the next hotkey the user presses and returns it as the settings write it, or
/// `None` when they pressed Escape or nothing, `stop_recording_hotkey` was called, or another call
/// of this took its place. Refuses one that would get in the way of typing with the reason's name
/// (see `platform::hotkey::Unusable`), and "permission" when keys cannot be heard yet. Does not
/// save it.
#[tauri::command]
pub async fn record_hotkey(app: AppHandle) -> Result<Option<String>> {
    let recorded = blocking(move || {
        hotkey::record(&app).map_err(|error| match error {
            platform::PlatformError::PermissionMissing(_) => "permission".into(),
            error => error.to_string(),
        })
    });
    match recorded.await? {
        Some(hotkey) => hotkey.check().map(|()| Some(hotkey.to_string())).map_err(|why| why.to_string()),
        None => Ok(None),
    }
}

/// The user went elsewhere: the next keys they press are not meant for the setting.
#[tauri::command]
pub fn stop_recording_hotkey() {
    hotkey::stop_recording();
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
pub fn delete_history_item(app: AppHandle, state: State<'_, AppState>, id: String) -> Result<()> {
    let removed = state.history().remove(&id).map_err(|error| error.to_string());
    if removed.is_ok() {
        crate::tray::forget(&app, Some(&id));
    }
    removed
}

#[tauri::command]
pub fn clear_history(app: AppHandle, state: State<'_, AppState>) -> Result<()> {
    let cleared = state.history().clear().map_err(|error| error.to_string());
    // On an error too: part of it may be gone all the same.
    crate::tray::forget(&app, None);
    cleared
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

/// May wait for a model that is just being loaded.
#[tauri::command]
pub async fn delete_model(app: AppHandle, id: String) -> Result<()> {
    blocking(move || models::delete(&app.state::<AppState>(), &id)).await
}

#[tauri::command]
pub fn cancel_download(app: AppHandle, id: String) {
    models::cancel_download(&app, &id);
}

#[tauri::command]
pub async fn list_input_devices() -> Vec<String> {
    spawn_blocking(speech::input_devices).await.unwrap_or_default()
}

/// Field names match `AppInfo` in ui/shared/api.ts.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AppInfo {
    version: String,
    platform: &'static str,
    /// The system's own recognizer is there (macOS 26 and later).
    apple_speech: bool,
    /// What to run in a terminal where the system has nothing to ask for permissions with (Linux).
    permission_command: Option<String>,
    /// Files that could not be read at launch and were set aside.
    damaged: Vec<String>,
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
    AppInfo {
        version: app.package_info().version.to_string(),
        platform,
        apple_speech: speech::apple::available(),
        permission_command: platform::permissions::command(),
        damaged: crate::files::damaged(),
    }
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

/// How things stand, for a page that has just started to listen for 'dictation-state' events.
#[tauri::command]
pub fn get_dictation_state(state: State<'_, AppState>) -> DictationState {
    state.dictations.state()
}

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

/// The walkthrough shows `sample` as if it were selected: the rewrite key works on it while 道 is in
/// front, and the result comes as a 'dictation-done' event. `None` when it is over.
#[tauri::command]
pub fn practise_rewrite(state: State<'_, AppState>, sample: Option<String>) {
    state.set_practice(sample);
}

/// The tray's menu follows the interface language.
#[tauri::command]
pub async fn set_tray_words(app: AppHandle, words: crate::tray::Words) {
    crate::tray::set_words(&app, words);
}

/// The capsule's pill has another size now, in logical pixels.
#[tauri::command]
pub fn set_pill_size(app: AppHandle, width: f64, height: f64) {
    crate::windows::set_pill(&app, (width, height));
}

/// The user chose another interface language in the main window. `language` is its name there
/// (`UiLang` in ui/shared/lang.ts); this side has no list of them.
#[tauri::command]
pub async fn change_language(app: AppHandle, language: String, words: crate::tray::Words) {
    crate::events::language_changed(&app, &language);
    crate::tray::set_words(&app, words);
}

async fn blocking<T: Send + 'static>(
    work: impl FnOnce() -> std::result::Result<T, String> + Send + 'static,
) -> std::result::Result<T, String> {
    spawn_blocking(work).await.map_err(|e| e.to_string())?
}
