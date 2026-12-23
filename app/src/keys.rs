//! API keys, kept in the system's credential store (macOS Keychain, Windows Credential
//! Manager, Secret Service on Linux). They never reach the UI or a file.

use cloud::llm::Provider;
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
    /// The language model service in the Dictate settings. Each has a key of its own, and so has
    /// each address of Local and Custom, so that choosing another never sends it the last one's.
    Llm,
}

/// The language model service a key is for, and where the settings say it is.
#[derive(Clone, Copy)]
pub struct LlmServer<'a> {
    pub service: &'static Provider,
    pub address: &'a str,
}

impl LlmServer<'_> {
    /// `service` at the address it has before the user enters one.
    pub fn of(service: &'static Provider) -> Self {
        Self { service, address: service.base_url }
    }
}

impl KeyName {
    pub const ALL: [Self; 3] = [Self::Openai, Self::Openrouter, Self::Llm];

    /// The name it is stored under. Where the user enters the address, that includes the server's:
    /// a key never goes to another one than it was entered for. None while there is no address.
    fn account(self, llm: LlmServer<'_>) -> Option<String> {
        let id = llm.service.id;
        match self {
            Self::Openai => Some("openai".into()),
            Self::Openrouter => Some("openrouter".into()),
            Self::Llm if llm.service.takes_address() => {
                cloud::origin(llm.address).map(|origin| format!("llm-{id} {origin}"))
            }
            Self::Llm => Some(format!("llm-{id}")),
        }
    }
}

/// The stored key, or an empty string when there is none. An error when the store refuses: it is
/// locked, or the user did not allow it.
pub fn get(name: KeyName, llm: LlmServer<'_>) -> Result<String, String> {
    name.account(llm).map_or(Ok(String::new()), |account| Keychain.read(&account))
}

/// Stores `value`; an empty value deletes the key.
pub fn set(name: KeyName, llm: LlmServer<'_>, value: &str) -> Result<(), String> {
    let account = name.account(llm).ok_or("Enter the address first: the key is only for the server there")?;
    Keychain.write(&account, value.trim())
}

/// Puts the keys earlier versions stored where [`get`] looks now. `chosen`: the language model
/// service in the settings.
pub fn sort_old_llm_keys(chosen: LlmServer<'_>) {
    sort(&Keychain, chosen);
}

fn sort(store: &impl Store, chosen: LlmServer<'_>) {
    // At first there was one key for whichever service was chosen. It goes to the service it
    // belongs to: the one its beginning names, else the one chosen now.
    move_key(store, "llm", |key| {
        KeyName::Llm.account(owner_of(key).and_then(cloud::llm::provider).map_or(chosen, LlmServer::of))
    });
    // Then Local and Custom had one each, sent to whichever address was entered. It goes to the
    // address there is now. Without one nobody can tell whose it is, so it is kept, but not sent
    // anywhere again.
    for service in cloud::llm::PROVIDERS.iter().filter(|service| service.takes_address()) {
        let server = if service.id == chosen.service.id { chosen } else { LlmServer::of(service) };
        let old = format!("llm-{}", service.id);
        let unknown = format!("{old} (address unknown)");
        move_key(store, &old, |_| KeyName::Llm.account(server).or(Some(unknown)));
    }
}

/// Moves the key stored as `old`, if there is one, to the entry `new_for` names for it. The old
/// entry goes only when the new one can be read back.
fn move_key(store: &impl Store, old: &str, new_for: impl FnOnce(&str) -> Option<String>) {
    let Ok(key) = store.read(old) else { return };
    if key.is_empty() {
        return;
    }
    let Some(new) = new_for(&key) else { return };
    // an entry there already is newer
    let moved = match store.read(&new) {
        Ok(there) if there.is_empty() => store.write(&new, &key).and_then(|()| store.read(&new)).map(|now| now == key),
        other => other.map(|_| true),
    };
    match moved {
        Ok(true) => {
            log::info!("the key stored as {old} has a new place");
            let _ = store.write(old, "");
        }
        _ => log::warn!("the key stored as {old} could not be moved"),
    }
}

/// The service whose keys start like this.
fn owner_of(key: &str) -> Option<&'static str> {
    [("sk-or-", "openrouter"), ("vck_", "vercel"), ("sk-proj-", "openai")]
        .into_iter()
        .find_map(|(start, service)| key.starts_with(start).then_some(service))
}

/// Where keys are kept. The tests have a place of their own, so they never touch the user's.
trait Store {
    /// Empty when there is no such entry.
    fn read(&self, account: &str) -> Result<String, String>;
    /// An empty value deletes the entry.
    fn write(&self, account: &str, value: &str) -> Result<(), String>;
}

struct Keychain;

impl Store for Keychain {
    fn read(&self, account: &str) -> Result<String, String> {
        match keyring::Entry::new(SERVICE, account).and_then(|entry| entry.get_password()) {
            Ok(key) => Ok(key),
            Err(keyring::Error::NoEntry) => Ok(String::new()),
            Err(error) => {
                log::warn!("the keychain gave no key: {error}");
                Err(format!("the keychain gave no key: {error}"))
            }
        }
    }

    fn write(&self, account: &str, value: &str) -> Result<(), String> {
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
}

#[cfg(test)]
mod tests {
    use std::cell::RefCell;
    use std::collections::BTreeMap;

    use super::*;

    #[derive(Default)]
    struct Memory {
        entries: RefCell<BTreeMap<String, String>>,
        /// Takes nothing new, like a locked keychain.
        full: bool,
    }

    impl Memory {
        fn with(entries: &[(&str, &str)]) -> Self {
            let entries = entries.iter().map(|&(account, key)| (account.into(), key.into())).collect();
            Self { entries: RefCell::new(entries), full: false }
        }

        fn after_sorting(self, chosen: LlmServer<'_>) -> Vec<(String, String)> {
            sort(&self, chosen);
            self.entries.into_inner().into_iter().collect()
        }
    }

    impl Store for Memory {
        fn read(&self, account: &str) -> Result<String, String> {
            Ok(self.entries.borrow().get(account).cloned().unwrap_or_default())
        }

        fn write(&self, account: &str, value: &str) -> Result<(), String> {
            if self.full {
                return Err("locked".into());
            }
            let mut entries = self.entries.borrow_mut();
            if value.is_empty() {
                entries.remove(account)
            } else {
                entries.insert(account.into(), value.into())
            };
            Ok(())
        }
    }

    fn server<'a>(id: &str, address: &'a str) -> LlmServer<'a> {
        LlmServer { service: cloud::llm::provider(id).unwrap(), address }
    }

    fn entries(expected: &[(&str, &str)]) -> Vec<(String, String)> {
        expected.iter().map(|&(account, key)| (account.into(), key.into())).collect()
    }

    #[test]
    fn every_language_model_service_has_its_own_entry() {
        let account = |name: KeyName, id| name.account(LlmServer::of(cloud::llm::provider(id).unwrap())).unwrap();
        assert_eq!(account(KeyName::Llm, "vercel"), "llm-vercel");
        assert_ne!(account(KeyName::Llm, "vercel"), account(KeyName::Llm, "deepseek"));
        assert_eq!(account(KeyName::Openrouter, "vercel"), "openrouter");
    }

    #[test]
    fn a_key_for_an_address_belongs_to_the_server_there() {
        let account = |address| KeyName::Llm.account(server("custom", address));
        let a = account("https://a.example/v1").unwrap();
        assert_eq!(a, "llm-custom https://a.example");
        assert_eq!(account("https://a.example/v2/chat/completions"), Some(a.clone()), "the same server");
        for other in ["https://b.example/v1", "http://a.example/v1", "https://a.example:8443/v1"] {
            assert_ne!(account(other), Some(a.clone()), "{other}");
        }
        assert_eq!(account(""), None);
        assert_eq!(get(KeyName::Llm, server("custom", "")), Ok(String::new()));
        assert!(set(KeyName::Llm, server("custom", ""), "sk-fake").is_err(), "nobody could tell whose it is");
    }

    #[test]
    fn an_old_key_of_an_entered_address_moves_to_the_server_there() {
        let sorted = Memory::with(&[("llm-custom", "a"), ("llm-local", "b")])
            .after_sorting(server("custom", "https://a.example/v1"));
        assert_eq!(
            sorted,
            entries(&[("llm-custom https://a.example", "a"), ("llm-local http://localhost:11434", "b")])
        );

        let newer = Memory::with(&[("llm-custom", "old"), ("llm-custom https://a.example", "new")]);
        let sorted = newer.after_sorting(server("custom", "https://a.example/v1"));
        assert_eq!(sorted, entries(&[("llm-custom https://a.example", "new")]));
    }

    #[test]
    fn an_old_key_of_an_unknown_address_is_kept_and_goes_to_no_other() {
        let sorted = Memory::with(&[("llm-custom", "a")]).after_sorting(server("vercel", ""));
        assert_eq!(sorted, entries(&[("llm-custom (address unknown)", "a")]));
        let store = Memory { entries: RefCell::new(sorted.into_iter().collect()), full: false };
        let later = store.after_sorting(server("custom", "https://b.example/v1"));
        assert_eq!(later, entries(&[("llm-custom (address unknown)", "a")]));
    }

    #[test]
    fn the_first_key_goes_to_the_service_it_names() {
        let named = Memory::with(&[("llm", "sk-or-v1-fake")]).after_sorting(server("deepseek", ""));
        assert_eq!(named, entries(&[("llm-openrouter", "sk-or-v1-fake")]));
        let unnamed = Memory::with(&[("llm", "sk-fake")]).after_sorting(server("custom", "https://a.example/v1"));
        assert_eq!(unnamed, entries(&[("llm-custom https://a.example", "sk-fake")]));
    }

    #[test]
    fn a_key_that_cannot_be_moved_stays_where_it_is() {
        let store = Memory { full: true, ..Memory::with(&[("llm-custom", "a")]) };
        assert_eq!(store.after_sorting(server("custom", "https://a.example/v1")), entries(&[("llm-custom", "a")]));
    }

    #[test]
    fn an_old_key_is_known_by_its_beginning() {
        assert_eq!(owner_of("sk-or-v1-fake"), Some("openrouter"));
        assert_eq!(owner_of("vck_fake"), Some("vercel"));
        assert_eq!(owner_of("sk-fake"), None, "DeepSeek and others write theirs like this");
    }
}
