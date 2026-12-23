//! The models a service offers now, read from its own list, so new models show up and retired
//! ones go without an update of Dao. What to suggest is written as families such as
//! `qwen/qwen*-flash`: the newest model of each family is suggested, so a new version takes
//! the place of the old one by itself.

mod family;
mod parse;

use std::time::Duration;

use serde::{Deserialize, Serialize};

pub use family::Family;

use crate::llm::Provider;
use crate::{address, http};

/// Lists are large (OpenRouter's is about 1 MB) but only read when Settings asks.
const TIMEOUT: Duration = Duration::from_secs(15);
const OPENROUTER_SPEECH: &str = "https://openrouter.ai/api/v1/models?output_modalities=transcription";
/// The same models with what each takes; it has no prices.
const OPENROUTER_SPEECH_PARAMETERS: &str = "https://openrouter.ai/api/v1/audio/transcriptions/models";
const OPENAI_MODELS: &str = "https://api.openai.com/v1/models";

/// Field names match `Catalog` in ui/shared/api.ts.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Catalog {
    /// Ids to suggest, best first; the first is the default.
    pub suggested: Vec<String>,
    /// Everything usable, newest first.
    pub models: Vec<CatalogModel>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CatalogModel {
    pub id: String,
    pub name: String,
    /// US dollars per million tokens sent and received (language models).
    pub price_in: Option<f64>,
    pub price_out: Option<f64>,
    /// US dollars per minute of audio (speech models).
    pub price_per_minute: Option<f64>,
    /// The service says no provider of this model trains on what it is sent.
    pub no_training: bool,
    /// The family pattern this model was suggested for, and what we know of that family.
    pub family: Option<String>,
    pub note: String,
    /// Seconds since 1970 when the service added it; 0 when it does not say.
    pub created: i64,
    /// Speech models: whether it takes words to listen for (`keyterms`), such as the names and
    /// terms on screen. None when the service does not say.
    pub word_hints: Option<bool>,
}

/// What a list is wanted for: the models in it that can do that.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Language,
    Speech,
}

/// The language models of `provider` at `base_url`. Public lists are read without the key.
pub fn language_models(provider: &Provider, base_url: &str, key: &str) -> Result<Catalog, String> {
    let list = address::call(base_url, "models")
        .filter(|_| address::is_allowed(base_url))
        .ok_or("the address must start with https:// (http:// only on this network)")?;
    if provider.needs_key && !provider.public_list && key.trim().is_empty() {
        return Err(NO_KEY.into());
    }
    let key = if provider.public_list { "" } else { key };
    read(list.as_str(), key, Kind::Language, provider.families)
}

/// OpenRouter's speech models, with which of them take word hints; both lists are public.
pub fn openrouter_speech_models() -> Result<Catalog, String> {
    let mut catalog = read(OPENROUTER_SPEECH, "", Kind::Speech, &crate::transcription::OPENROUTER_FAMILIES)?;
    // the second list only adds what each model takes; without it the models are still usable
    match get(OPENROUTER_SPEECH_PARAMETERS, "").map(|body| parse::models_taking_keyterms(&body)) {
        Ok(Some(taking)) => {
            for model in &mut catalog.models {
                model.word_hints = Some(taking.contains(&model.id));
            }
        }
        // what it answered is in the log already
        Ok(None) | Err(_) => log::info!("OpenRouter's speech parameters could not be read"),
    }
    Ok(catalog)
}

/// OpenAI's speech models; its list needs the key.
pub fn openai_speech_models(key: &str) -> Result<Catalog, String> {
    if key.trim().is_empty() {
        return Err(NO_KEY.into());
    }
    read(OPENAI_MODELS, key, Kind::Speech, &crate::transcription::OPENAI_FAMILIES)
}

fn get(url: &str, key: &str) -> Result<Vec<u8>, String> {
    let mut request = http::get(url).timeout(TIMEOUT);
    if !key.trim().is_empty() {
        request = request.bearer_auth(key.trim());
    }
    http::send(request).map_err(|failure| failure.reason())
}

/// The reason given when a service only shows its list with a key; the window words it.
pub const NO_KEY: &str = "noKey";

fn read(url: &str, key: &str, kind: Kind, families: &'static [Family]) -> Result<Catalog, String> {
    let body = get(url, key)?;
    let models = parse::models(&body, kind).ok_or("the service's model list could not be read")?;
    Ok(family::suggest(models, families))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::llm::provider;
    use crate::test_server::Server;

    #[test]
    fn the_list_is_next_to_the_chat_call_whichever_of_them_was_entered() {
        let server = Server::start(|_| "200 OK\r\n\r\n{\"data\": [{\"id\": \"qwen3:8b\"}]}".into());
        let local = provider("local").unwrap();
        for entered in ["/v1", "/v1/", "/v1/chat/completions"] {
            let catalog = language_models(local, &format!("{}{entered}", server.url), "").unwrap();
            assert_eq!(catalog.models[0].id, "qwen3:8b");
        }
        assert!(server.requests().iter().all(|request| request.starts_with("GET /v1/models ")));
    }

    #[test]
    fn an_address_without_the_v1_is_said_to_be_wrong() {
        let server = Server::start(|_| "404 Not Found\r\n\r\n404 page not found".into());
        let list = language_models(provider("local").unwrap(), &server.url, "");
        assert_eq!(list, Err("no service at this address".into()));
    }
}
