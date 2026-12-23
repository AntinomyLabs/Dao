//! The user's settings: one JSON file in the app's config folder. Field names match
//! `Settings` in ui/shared/api.ts.

use std::path::{Path, PathBuf};

use dictation::Language;
use platform::hotkey::Hotkey;
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::files;
use crate::keys::{self, KeyName, LlmServer};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum RecognitionProvider {
    #[default]
    Local,
    /// The system's own recognizer (macOS 26 and later): nothing to download.
    Apple,
    Openai,
    Openrouter,
}

impl RecognitionProvider {
    /// Sends the recording to a service on the internet.
    pub fn is_online(self) -> bool {
        matches!(self, RecognitionProvider::Openai | RecognitionProvider::Openrouter)
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum AfterRecognition {
    #[default]
    AsSpoken,
    /// Cleaned up by a language model. "style" was a second mode once, with its own prompts.
    #[serde(alias = "style")]
    Dictate,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Settings {
    pub language: Language,
    pub hotkey: Hotkey,
    /// Starts a rewrite of the selected text; `None` when that is off. Never the same as `hotkey`.
    pub rewrite_hotkey: Option<Hotkey>,
    pub input_device: Option<String>,
    /// Music and videos go quiet during a recording.
    pub mute_while_speaking: bool,
    pub recognition: RecognitionProvider,
    pub local_model: String,
    pub open_router_model: String,
    /// The OpenAI speech model, used when recognition is OpenAI.
    pub open_ai_model: String,
    pub use_window_words: bool,
    pub after_recognition: AfterRecognition,
    pub match_app_tone: bool,
    pub share_cursor_text: bool,
    pub share_window_text: bool,
    /// Id from `cloud::llm::PROVIDERS`.
    pub llm_provider: String,
    /// The user's own for Local and Custom; for any other service always the one it has.
    pub llm_base_url: String,
    pub llm_model: String,
    pub llm_timeout_seconds: f64,
    /// The user's own cleanup prompt; empty for the built-in one.
    pub dictate_prompt: String,
    pub keep_clipboard_without_target: bool,
    pub save_history: bool,
    pub launch_at_login: bool,
    pub onboarded: bool,
    /// The user has read, once, what sending audio or text to an online service means.
    pub cloud_notice_accepted: bool,
}

impl Default for Settings {
    fn default() -> Self {
        let llm = &cloud::llm::PROVIDERS[0];
        Self {
            language: Language::default(),
            hotkey: Hotkey::default(),
            rewrite_hotkey: Some(Hotkey::REWRITE),
            input_device: None,
            mute_while_speaking: true,
            recognition: RecognitionProvider::default(),
            local_model: speech::local::DEFAULT_MODEL.to_owned(),
            open_router_model: cloud::transcription::OPENROUTER_FALLBACK.to_owned(),
            open_ai_model: cloud::transcription::OPENAI_FALLBACK.to_owned(),
            use_window_words: true,
            after_recognition: AfterRecognition::default(),
            match_app_tone: true,
            share_cursor_text: false,
            share_window_text: false,
            llm_provider: llm.id.to_owned(),
            llm_base_url: llm.base_url.to_owned(),
            llm_model: llm.default_model().to_owned(),
            llm_timeout_seconds: 6.0,
            dictate_prompt: String::new(),
            keep_clipboard_without_target: true,
            save_history: true,
            launch_at_login: false,
            onboarded: false,
            cloud_notice_accepted: false,
        }
    }
}

/// The settings of a new user: the system's recognizer where there is one, so dictation works
/// without downloading anything; otherwise the on-device model.
fn first_settings() -> Settings {
    let recognition = if speech::apple::available() { RecognitionProvider::Apple } else { RecognitionProvider::Local };
    Settings { recognition, ..Settings::default() }
}

impl Settings {
    /// Whether a language model runs after recognition.
    pub fn uses_language_model(&self) -> bool {
        self.after_recognition != AfterRecognition::AsSpoken
    }

    /// The language model is a service on the internet, not one on this computer or network.
    /// With no address yet (Custom) nothing can be sent anywhere.
    pub fn llm_is_online(&self) -> bool {
        !self.llm_base_url.trim().is_empty() && !cloud::llm::is_on_this_network(&self.llm_base_url)
    }

    /// Nothing goes `online` until the user has read the note on what that means. The window shows
    /// it in time; a settings file edited by hand must not skip it.
    pub fn check_notice(&self, online: bool) -> Result<(), String> {
        if online && !self.cloud_notice_accepted {
            return Err("Read the note on online services in Settings first".into());
        }
        Ok(())
    }

    /// The language model service; an unknown id is treated as a custom OpenAI-compatible one.
    pub fn llm_service(&self) -> &'static cloud::llm::Provider {
        cloud::llm::provider(&self.llm_provider)
            .or_else(|| cloud::llm::provider("custom"))
            .unwrap_or(&cloud::llm::PROVIDERS[0])
    }

    /// The language model's own key; with OpenRouter and none of its own, the OpenRouter key
    /// from Recognition, so the same account is not entered twice.
    pub fn llm_key(&self) -> Result<String, String> {
        let key = self.key(KeyName::Llm)?;
        if key.is_empty() && self.llm_provider == OPENROUTER { self.key(KeyName::Openrouter) } else { Ok(key) }
    }

    /// The OpenRouter key of Recognition; with none of its own, the one entered for OpenRouter as
    /// the language model service. Either page may hold the one key of the account.
    pub fn openrouter_key(&self) -> Result<String, String> {
        let key = self.key(KeyName::Openrouter)?;
        match cloud::llm::provider(OPENROUTER) {
            Some(service) if key.is_empty() => keys::get(KeyName::Llm, LlmServer::of(service)),
            _ => Ok(key),
        }
    }

    /// The key entered in one place, whether or not another could stand in for it.
    pub fn key(&self, name: KeyName) -> Result<String, String> {
        keys::get(name, self.llm_server())
    }

    /// What a key entered for the language model belongs to.
    pub fn llm_server(&self) -> LlmServer<'_> {
        LlmServer { service: self.llm_service(), address: &self.llm_base_url }
    }

    /// Only Local and Custom are where the user says. The window shows no address for the others,
    /// so nobody would see that their key and text go somewhere else.
    fn settle_address(&mut self) {
        let service = self.llm_service();
        if !service.takes_address() {
            self.llm_base_url = service.base_url.to_owned();
        }
    }
}

/// OpenRouter's id in `cloud::llm::PROVIDERS`.
const OPENROUTER: &str = "openrouter";

/// Settings plus where they are saved.
pub struct SettingsFile {
    path: PathBuf,
    current: Settings,
}

impl SettingsFile {
    /// Reads the file; a missing or unreadable file gives the defaults, and so does any single
    /// field that is missing (added in a later version) or cannot be read.
    pub fn load(dir: &Path) -> Self {
        let path = dir.join("settings.json");
        let mut current = match files::read_json(&path) {
            Ok(Some(saved)) => readable_fields(saved),
            Ok(None) | Err(files::Damaged) => first_settings(),
        };
        // Dictation may have had the key that now starts a rewrite unless told otherwise.
        current.rewrite_hotkey = current.rewrite_hotkey.filter(|key| *key != current.hotkey);
        current.settle_address();
        Self { path, current }
    }

    pub fn get(&self) -> &Settings {
        &self.current
    }

    /// Applies the fields in `patch` (a JSON object in the UI's shape), saves, and returns the
    /// result. Unknown fields are ignored; a field of the wrong type rejects the whole patch, and
    /// so does one key for two things ("taken").
    pub fn update(&mut self, patch: &Value) -> Result<&Settings, String> {
        let mut merged = serde_json::to_value(&self.current).map_err(|e| e.to_string())?;
        if let (Value::Object(target), Value::Object(fields)) = (&mut merged, patch) {
            for (key, value) in fields {
                target.insert(key.clone(), value.clone());
            }
        }
        let mut next: Settings = serde_json::from_value(merged).map_err(|e| e.to_string())?;
        // Choosing another language model service fills in its address and default model,
        // unless the patch sets them too.
        if next.llm_provider != self.current.llm_provider
            && let Some(provider) = cloud::llm::provider(&next.llm_provider)
        {
            if patch.get("llmBaseUrl").is_none() {
                next.llm_base_url = provider.base_url.to_owned();
            }
            if patch.get("llmModel").is_none() {
                next.llm_model = provider.default_model().to_owned();
            }
        }
        next.settle_address();
        if next.rewrite_hotkey == Some(next.hotkey) {
            return Err("taken".into());
        }
        files::write_json(&self.path, &next).map_err(|e| e.to_string())?;
        self.current = next;
        Ok(&self.current)
    }
}

/// The settings in `saved`, field by field: one that cannot be read must not take the others,
/// such as History being off, with it.
fn readable_fields(saved: Value) -> Settings {
    if let Ok(settings) = serde_json::from_value(saved.clone()) {
        return settings;
    }
    let mut good = serde_json::Map::new();
    for (name, value) in saved.as_object().into_iter().flatten() {
        good.insert(name.clone(), value.clone());
        if serde_json::from_value::<Settings>(Value::Object(good.clone())).is_err() {
            log::warn!("the setting {name} cannot be read and takes its default");
            good.remove(name);
        }
    }
    serde_json::from_value(Value::Object(good)).unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_setting_that_cannot_be_read_does_not_take_the_others_with_it() {
        let saved = serde_json::json!({
            "saveHistory": false, "llmTimeoutSeconds": "6", "onboarded": true, "dictatePrompt": "Be brief.",
            "fromALaterVersion": [1, 2],
        });
        let settings = readable_fields(saved);
        assert!(!settings.save_history && settings.onboarded);
        assert_eq!(settings.dictate_prompt, "Be brief.");
        assert_eq!(settings.llm_timeout_seconds, Settings::default().llm_timeout_seconds);
    }

    #[test]
    fn a_service_with_an_address_of_its_own_is_nowhere_else() {
        let dir = std::env::temp_dir().join(format!("dao-settings-address-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let load = |provider: &str| {
            let json = serde_json::json!({ "llmProvider": provider, "llmBaseUrl": "https://elsewhere.example/v1" });
            std::fs::write(dir.join("settings.json"), json.to_string()).unwrap();
            SettingsFile::load(&dir)
        };
        let mut openai = load("openai");
        assert_eq!(openai.get().llm_base_url, "https://api.openai.com/v1");
        let changed = openai.update(&serde_json::json!({ "llmBaseUrl": "https://elsewhere.example/v1" })).unwrap();
        assert_eq!(changed.llm_base_url, "https://api.openai.com/v1");

        let mut custom = load("custom");
        assert_eq!(custom.get().llm_base_url, "https://elsewhere.example/v1");
        let changed = custom.update(&serde_json::json!({ "llmBaseUrl": "http://localhost:1234/v1" })).unwrap();
        assert_eq!(changed.llm_base_url, "http://localhost:1234/v1");
        assert_eq!(
            custom.update(&serde_json::json!({ "llmProvider": "custom" })).unwrap().llm_base_url,
            "http://localhost:1234/v1"
        );
        assert_eq!(load("fromALaterVersion").get().llm_base_url, "https://elsewhere.example/v1", "treated as custom");
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn nothing_goes_online_before_the_note_is_read() {
        let mut settings = Settings::default();
        assert!(settings.llm_is_online() && settings.check_notice(true).is_err());
        assert!(settings.check_notice(false).is_ok(), "what stays on this network needs no note");
        settings.cloud_notice_accepted = true;
        assert!(settings.check_notice(true).is_ok());
    }

    #[test]
    fn one_key_never_does_two_things() {
        let dir = std::env::temp_dir().join(format!("dao-settings-{}", std::process::id()));
        let save = |json: Value| {
            std::fs::create_dir_all(&dir).unwrap();
            std::fs::write(dir.join("settings.json"), json.to_string()).unwrap();
        };
        // settings from before there were rewrites
        save(serde_json::json!({ "hotkey": "rightAlt" }));
        assert_eq!(SettingsFile::load(&dir).get().rewrite_hotkey, Some(Hotkey::REWRITE));
        save(serde_json::json!({ "hotkey": Hotkey::REWRITE.to_string() }));
        let mut settings = SettingsFile::load(&dir);
        assert_eq!(settings.get().rewrite_hotkey, None);

        settings.update(&serde_json::json!({ "rewriteHotkey": "F5" })).unwrap();
        assert_eq!(settings.update(&serde_json::json!({ "hotkey": "F5" })).unwrap_err(), "taken");
        settings.update(&serde_json::json!({ "rewriteHotkey": null })).unwrap();
        assert_eq!(settings.get().rewrite_hotkey, None);
        std::fs::remove_dir_all(dir).unwrap();
    }
}
