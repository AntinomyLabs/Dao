//! The model lists Settings shows, read from the services and kept for a while: opening Settings
//! does not ask the service every time, and a list read once is still there offline.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use cloud::catalog::{self, Catalog};
use serde::{Deserialize, Serialize};

use crate::files;
use crate::keys::KeyName;
use crate::session::Why;
use crate::settings::{RecognitionProvider, Settings};

/// A list younger than this is shown without asking the service again.
const FRESH_FOR: Duration = Duration::from_secs(6 * 60 * 60);

/// Which list Settings wants, for the services chosen in the settings.
#[derive(Clone, Copy, Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum ListFor {
    /// The language model service of Dictate.
    LanguageModel,
    /// The online recognition service.
    Recognition,
}

/// Field names match `ModelList` in ui/shared/api.ts.
#[derive(Clone, Debug, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ModelList {
    #[serde(flatten)]
    catalog: Catalog,
    /// When the list was read, in seconds since 1970; none when there is no list.
    fetched_at: Option<u64>,
    /// Why the service could not be asked; the list, if any, is then an older one.
    error: Option<Why>,
}

#[derive(Serialize, Deserialize)]
struct Kept {
    fetched_at: u64,
    catalog: Catalog,
}

pub struct Catalogs {
    path: PathBuf,
    kept: Mutex<BTreeMap<String, Kept>>,
}

impl Catalogs {
    pub fn load(cache_dir: &Path) -> Self {
        let path = cache_dir.join("model-lists.json");
        let kept = files::read_json(&path).ok().flatten().unwrap_or_default();
        Self { path, kept: Mutex::new(kept) }
    }

    /// The list for `list_for`, asking the service when the one kept is old, or when `refresh`.
    /// Blocks while it asks: call it from a plain thread.
    pub fn get(&self, settings: &Settings, list_for: ListFor, refresh: bool) -> ModelList {
        let Some((name, read)) = source(settings, list_for) else {
            return ModelList::default();
        };
        let now = now();
        let kept =
            self.kept.lock().unwrap_or_else(|p| p.into_inner()).get(&name).map(|k| (k.fetched_at, k.catalog.clone()));
        if let Some((fetched_at, catalog)) = &kept
            && !refresh
            && now.saturating_sub(*fetched_at) < FRESH_FOR.as_secs()
        {
            return ModelList { catalog: catalog.clone(), fetched_at: Some(*fetched_at), error: None };
        }
        match read() {
            Ok(catalog) => {
                let mut all = self.kept.lock().unwrap_or_else(|p| p.into_inner());
                all.insert(name, Kept { fetched_at: now, catalog: catalog.clone() });
                if let Err(error) = files::write_json(&self.path, &*all) {
                    log::warn!("model lists not kept: {error}");
                }
                ModelList { catalog, fetched_at: Some(now), error: None }
            }
            Err(error) => {
                let why = Why::of(&error);
                log::info!("the model list for {list_for:?} was not read: {}", why.in_log());
                let (fetched_at, catalog) =
                    kept.map_or((None, Catalog::default()), |(at, catalog)| (Some(at), catalog));
                ModelList { catalog, fetched_at, error: Some(why) }
            }
        }
    }
}

type Read = Box<dyn FnOnce() -> Result<Catalog, String>>;

/// The name the list is kept under, and how to read it; none for services without a list, and for
/// a language model that nothing uses.
fn source(settings: &Settings, list_for: ListFor) -> Option<(String, Read)> {
    match list_for {
        ListFor::LanguageModel => {
            if !settings.uses_language_model() && settings.rewrite_hotkey.is_none() {
                return None;
            }
            let provider = settings.llm_service();
            let base_url = settings.llm_base_url.trim().to_owned();
            let name = format!("llm {} {base_url}", provider.id);
            let settings = settings.clone();
            Some((
                name,
                Box::new(move || {
                    // Anyone may read a public list. The others go by the key, which like
                    // everything else stays here until the note on online services is read.
                    let key = if provider.public_list {
                        String::new()
                    } else {
                        settings.check_notice(settings.llm_is_online())?;
                        settings.llm_key()?
                    };
                    catalog::language_models(provider, &base_url, &key)
                }),
            ))
        }
        ListFor::Recognition => match settings.recognition {
            RecognitionProvider::Openrouter => {
                Some(("speech openrouter".into(), Box::new(catalog::openrouter_speech_models)))
            }
            RecognitionProvider::Openai => {
                let settings = settings.clone();
                let read = move || {
                    settings.check_notice(true)?;
                    catalog::openai_speech_models(&settings.key(KeyName::Openai)?)
                };
                Some(("speech openai".into(), Box::new(read)))
            }
            RecognitionProvider::Local | RecognitionProvider::Apple => None,
        },
    }
}

fn now() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::session::Cause;
    use crate::settings::AfterRecognition;

    fn settings(llm_provider: &str) -> Settings {
        let service = cloud::llm::provider(llm_provider).unwrap();
        Settings { llm_provider: service.id.into(), llm_base_url: service.base_url.into(), ..Settings::default() }
    }

    #[test]
    fn a_list_that_takes_a_key_is_not_read_before_the_note_is() {
        let mut openai = settings("openai");
        openai.recognition = RecognitionProvider::Openai;
        for list_for in [ListFor::LanguageModel, ListFor::Recognition] {
            let (_, read) = source(&openai, list_for).unwrap();
            assert_eq!(Why::of(&read().unwrap_err()).cause, Cause::Notice);
        }
    }

    #[test]
    fn a_language_model_that_nothing_uses_is_not_asked() {
        let mut settings = settings("openrouter");
        assert!(source(&settings, ListFor::LanguageModel).is_some(), "the rewrite key uses it");
        settings.rewrite_hotkey = None;
        assert!(source(&settings, ListFor::LanguageModel).is_none());
        settings.after_recognition = AfterRecognition::Dictate;
        assert!(source(&settings, ListFor::LanguageModel).is_some());
    }
}
