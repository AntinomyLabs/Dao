//! API keys, kept in the system's credential store (macOS Keychain, Windows Credential
//! Manager, Secret Service on Linux). They never reach the UI or a file.

use serde::{Deserialize, Serialize};

const SERVICE: &str = "com.aetherallan.dao";

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum KeyName {
    /// OpenAI, for online recognition.
    Openai,
    /// OpenRouter, for online recognition (and the language model when it has no key of its own).
    Openrouter,
    /// The language model service in the Dictate settings.
    Llm,
}

impl KeyName {
    pub const ALL: [Self; 3] = [Self::Openai, Self::Openrouter, Self::Llm];

    fn account(self) -> &'static str {
        match self {
            Self::Openai => "openai",
            Self::Openrouter => "openrouter",
            Self::Llm => "llm",
        }
    }
}

/// The stored key, or an empty string when there is none or the store is unavailable.
pub fn get(name: KeyName) -> String {
    keyring::Entry::new(SERVICE, name.account()).and_then(|entry| entry.get_password()).unwrap_or_default()
}

/// Stores `value`; an empty value deletes the key.
pub fn set(name: KeyName, value: &str) -> Result<(), String> {
    let entry = keyring::Entry::new(SERVICE, name.account()).map_err(|e| e.to_string())?;
    let value = value.trim();
    let result = if value.is_empty() {
        match entry.delete_credential() {
            Err(keyring::Error::NoEntry) => Ok(()),
            other => other,
        }
    } else {
        entry.set_password(value)
    };
    result.map_err(|e| e.to_string())
}
