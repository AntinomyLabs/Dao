//! API keys, kept in the system's credential store (macOS Keychain, Windows Credential
//! Manager, Secret Service on Linux). They never reach the UI or a file.

use serde::{Deserialize, Serialize};

const SERVICE: &str = "com.aetherallan.dao";

/// The places in Settings a key is entered.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum KeyName {
    /// OpenAI, for online recognition.
    Openai,
    /// OpenRouter, for online recognition.
    Openrouter,
    /// The language model service in the Dictate settings. Each service has a key of its own, so
    /// that choosing another never sends it the last one's.
    Llm,
}

impl KeyName {
    pub const ALL: [Self; 3] = [Self::Openai, Self::Openrouter, Self::Llm];

    /// The name it is stored under. `llm_provider`: the language model service it is for.
    fn account(self, llm_provider: &str) -> String {
        match self {
            Self::Openai => "openai".into(),
            Self::Openrouter => "openrouter".into(),
            Self::Llm => format!("llm-{llm_provider}"),
        }
    }
}

/// The stored key, or an empty string when there is none. An error when the store refuses: it is
/// locked, or the user did not allow it.
pub fn get(name: KeyName, llm_provider: &str) -> Result<String, String> {
    read(&name.account(llm_provider))
}

/// Stores `value`; an empty value deletes the key.
pub fn set(name: KeyName, llm_provider: &str, value: &str) -> Result<(), String> {
    write(&name.account(llm_provider), value.trim())
}

/// Earlier versions kept one key for whichever language model service was chosen. It goes to the
/// service it belongs to: the one its beginning names, else the one chosen now.
pub fn sort_old_llm_key(llm_provider: &str) {
    const OLD: &str = "llm";
    let Ok(key) = read(OLD) else { return };
    if key.is_empty() {
        return;
    }
    let owner = owner_of(&key).unwrap_or(llm_provider);
    let account = KeyName::Llm.account(owner);
    // an entry there already is newer
    let moved = match read(&account) {
        Ok(there) if there.is_empty() => write(&account, &key).and_then(|()| read(&account)).map(|now| now == key),
        other => other.map(|_| true),
    };
    match moved {
        Ok(true) => {
            log::info!("the language model key now belongs to {owner}");
            let _ = write(OLD, "");
        }
        _ => log::warn!("the language model key could not be moved to {owner}"),
    }
}

/// The service whose keys start like this.
fn owner_of(key: &str) -> Option<&'static str> {
    [("sk-or-", "openrouter"), ("vck_", "vercel"), ("sk-proj-", "openai")]
        .into_iter()
        .find_map(|(start, service)| key.starts_with(start).then_some(service))
}

fn read(account: &str) -> Result<String, String> {
    match keyring::Entry::new(SERVICE, account).and_then(|entry| entry.get_password()) {
        Ok(key) => Ok(key),
        Err(keyring::Error::NoEntry) => Ok(String::new()),
        Err(error) => {
            log::warn!("the keychain gave no key: {error}");
            Err(format!("the keychain gave no key: {error}"))
        }
    }
}

fn write(account: &str, value: &str) -> Result<(), String> {
    let entry = keyring::Entry::new(SERVICE, account).map_err(|e| e.to_string())?;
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_language_model_service_has_its_own_entry() {
        assert_eq!(KeyName::Llm.account("vercel"), "llm-vercel");
        assert_ne!(KeyName::Llm.account("vercel"), KeyName::Llm.account("deepseek"));
        assert_eq!(KeyName::Openrouter.account("vercel"), "openrouter");
    }

    #[test]
    fn an_old_key_is_known_by_its_beginning() {
        assert_eq!(owner_of("sk-or-v1-fake"), Some("openrouter"));
        assert_eq!(owner_of("vck_fake"), Some("vercel"));
        assert_eq!(owner_of("sk-fake"), None, "DeepSeek and others write theirs like this");
    }
}
