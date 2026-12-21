//! OpenRouter's speech to text: JSON with the audio in base64, one language, `keyterms` for the
//! models that take them, and a prompt for the providers that read one.

use std::time::Duration;

use base64::Engine;
use base64::engine::general_purpose::STANDARD as BASE64;
use reqwest::Url;
use reqwest::blocking::RequestBuilder;
use serde::Serialize;
use speech::{Audio, RecognitionError, RecognitionRequest, Recognizer};

use super::{
    CHECK_TIMEOUT, HINT_REFUSALS, NO_KEY, check_size, encode, hints, log_upload, require_key, time_limit, too_short,
    transcript,
};
use crate::failure::Failure;
use crate::http::{self, APP_NAME};

const KEY: &str = "https://openrouter.ai/api/v1/key";
const MODELS: &str = "https://openrouter.ai/api/v1/models";

/// Online recognition through OpenRouter, with any of its speech models
/// (see [`OPENROUTER_FAMILIES`](super::OPENROUTER_FAMILIES)).
#[derive(Clone)]
pub struct OpenRouterTranscriber {
    pub api_key: String,
    pub model: String,
}

/// OpenRouter keys start with `sk-or-`; used to point out a key pasted under another service.
pub fn is_openrouter_key(key: &str) -> bool {
    key.trim().starts_with("sk-or-")
}

#[derive(Serialize)]
struct Upload<'a> {
    model: &'a str,
    input_audio: InputAudio<'a>,
    /// ISO 639-1: OpenRouter takes a single language.
    language: &'a str,
    #[serde(skip_serializing_if = "<[_]>::is_empty")]
    keyterms: &'a [&'a str],
    #[serde(skip_serializing_if = "Option::is_none")]
    prompt: Option<&'a str>,
    provider: Routing,
}

/// Only providers that do not train on what they are sent may serve the request: OpenRouter
/// refuses it (404, "data policy") rather than route it to one that might.
#[derive(Serialize)]
struct Routing {
    data_collection: &'static str,
}

const NO_TRAINING: Routing = Routing { data_collection: "deny" };

/// Makers whose models took FLAC when tried (December 2026). Meta's answer HTTP 400 to anything
/// but WAV, so every other maker gets WAV.
const TAKE_FLAC: [&str; 3] = ["openai/", "microsoft/", "mistralai/"];

/// Makers whose models OpenRouter sends recordings of any size to.
const TAKE_LARGE: [&str; 2] = ["openai/", "groq/"];

fn takes_flac(model: &str) -> bool {
    TAKE_FLAC.iter().any(|maker| model.trim().starts_with(maker))
}

/// Terms named in the prompt as well, for providers that read a prompt but take no keyterms.
const PROMPT_TERMS: usize = 20;

/// Context for the providers that read a prompt (OpenAI, Alibaba and AssemblyAI behind
/// OpenRouter). The others ignore it, so unlike keyterms it is never refused.
fn prompt(app_name: Option<&str>, hints: &[&str]) -> Option<String> {
    let mut parts = Vec::new();
    if let Some(app) = app_name.map(str::trim).filter(|app| !app.is_empty()) {
        parts.push(format!("Voice dictation typed into {app}."));
    }
    if !hints.is_empty() {
        let terms = hints.iter().take(PROMPT_TERMS).copied().collect::<Vec<_>>().join(", ");
        parts.push(format!("Terms that may come up: {terms}."));
    }
    (!parts.is_empty()).then(|| parts.join(" "))
}

#[derive(Serialize)]
struct InputAudio<'a> {
    data: &'a str,
    format: &'a str,
}

impl OpenRouterTranscriber {
    /// Where recordings are uploaded; pass it to [`warm`](crate::warm) when recording starts.
    pub const ENDPOINT: &str = "https://openrouter.ai/api/v1/audio/transcriptions";

    /// Verifies the key, and that OpenRouter has the model, without uploading audio. `Ok` holds
    /// a line to show, `Err` the reason it failed. Both lookups are free.
    pub fn check_key(&self) -> Result<String, String> {
        let key = self.api_key.trim();
        if key.is_empty() {
            return Err(NO_KEY.into());
        }
        if self.model.trim().is_empty() {
            return Err("no model chosen".into());
        }
        let check = |request: RequestBuilder| http::send(request.timeout(CHECK_TIMEOUT));
        check(http::client().get(KEY).bearer_auth(key)).map_err(|failure| failure.reason())?;
        match check(http::client().get(model_url(&self.model))) {
            Ok(_) => Ok(format!("Key works. {} is available.", self.model)),
            Err(Failure::Status(404, _)) => Err(format!("OpenRouter has no model “{}”", self.model)),
            Err(failure) => Err(failure.reason()),
        }
    }

    fn upload(&self, api_key: &str, upload: &Upload<'_>, limit: Duration) -> RequestBuilder {
        http::client()
            .post(Self::ENDPOINT)
            .bearer_auth(api_key)
            // Lets OpenRouter attribute the requests to the app.
            .header("X-Title", APP_NAME)
            .json(upload)
            .timeout(limit)
    }
}

impl Recognizer for OpenRouterTranscriber {
    fn recognize(&self, audio: &Audio, request: &RecognitionRequest<'_>) -> Result<String, RecognitionError> {
        let key = require_key(&self.api_key)?;
        if too_short(audio) {
            return Ok(String::new());
        }
        let recording = encode(audio, takes_flac(&self.model));
        if !TAKE_LARGE.iter().any(|maker| self.model.trim().starts_with(maker)) {
            check_size(&recording)?;
        }
        let data = BASE64.encode(&recording.bytes);
        let hints = hints::select(request.hints);
        let prompt = prompt(request.app_name, &hints);
        log_upload("OpenRouter", &self.model, audio, data.len(), hints.len());
        let refusals_key = format!("openrouter/{}", self.model);
        let text = hints::send(&HINT_REFUSALS, &refusals_key, !hints.is_empty(), |with_hints| {
            let upload = Upload {
                model: &self.model,
                input_audio: InputAudio { data: &data, format: recording.format },
                language: request.language.iso639(),
                keyterms: if with_hints { &hints } else { &[] },
                prompt: prompt.as_deref(),
                provider: NO_TRAINING,
            };
            transcript(&http::send(self.upload(key, &upload, time_limit(audio)))?)
        })?;
        Ok(text)
    }
}

/// The public lookup that answers 404 for a model OpenRouter does not have.
fn model_url(model: &str) -> Url {
    let mut url = Url::parse(MODELS).expect("a valid URL");
    if let Ok(mut path) = url.path_segments_mut() {
        path.extend(model.trim().split('/')).push("endpoints");
    }
    url
}

#[cfg(test)]
mod tests {
    use serde_json::{Value, json};

    use super::*;

    fn sent(upload: &Upload<'_>) -> (reqwest::blocking::Request, Value) {
        let transcriber = OpenRouterTranscriber { api_key: "sk-or-v1-test".into(), model: upload.model.into() };
        let request = transcriber.upload("sk-or-v1-test", upload, Duration::from_secs(15)).build().unwrap();
        let body = serde_json::from_slice(request.body().unwrap().as_bytes().unwrap()).unwrap();
        (request, body)
    }

    #[test]
    fn the_upload_is_json_with_base64_wav_one_language_and_keyterms() {
        let wav = BASE64.encode(Audio::new(vec![0.1; 16_000]).to_wav());
        let upload = Upload {
            model: "openai/gpt-transcribe",
            input_audio: InputAudio { data: &wav, format: "wav" },
            language: dictation::Language::SimplifiedChinese.iso639(),
            keyterms: &["Redis", "GitHub"],
            prompt: Some("Voice dictation typed into Notes."),
            provider: NO_TRAINING,
        };
        let (request, body) = sent(&upload);
        assert_eq!(request.url().as_str(), OpenRouterTranscriber::ENDPOINT);
        assert_eq!(request.headers()["authorization"], "Bearer sk-or-v1-test");
        assert_eq!(request.headers()["x-title"], APP_NAME);
        assert_eq!(body["model"], "openai/gpt-transcribe");
        assert_eq!(body["language"], "zh");
        assert_eq!(body["keyterms"], json!(["Redis", "GitHub"]));
        assert_eq!(body["input_audio"]["format"], "wav");
        assert_eq!(body["prompt"], "Voice dictation typed into Notes.");
        assert_eq!(body["provider"], json!({"data_collection": "deny"}), "no provider that may train");
        let audio = BASE64.decode(body["input_audio"]["data"].as_str().unwrap()).unwrap();
        assert_eq!(&audio[..4], b"RIFF");
    }

    #[test]
    fn only_makers_known_to_take_flac_get_it() {
        assert!(takes_flac("openai/gpt-transcribe") && takes_flac("mistralai/voxtral-small-transcribe-3-0"));
        assert!(!takes_flac("meta/muse-voice-transcribe-1.0") && !takes_flac("someone/new-model"));
    }

    #[test]
    fn without_hints_keyterms_are_left_out() {
        let upload = Upload {
            model: "qwen/qwen3-asr-1.7b",
            input_audio: InputAudio { data: "", format: "wav" },
            language: "en",
            keyterms: &[],
            prompt: None,
            provider: NO_TRAINING,
        };
        let (_, body) = sent(&upload);
        assert_eq!(body["model"], "qwen/qwen3-asr-1.7b");
        assert!(body.get("keyterms").is_none() && body.get("prompt").is_none());
    }

    #[test]
    fn the_prompt_names_the_app_and_the_first_terms() {
        assert_eq!(
            prompt(Some("Xcode"), &["Tauri", "PostgreSQL"]).unwrap(),
            "Voice dictation typed into Xcode. Terms that may come up: Tauri, PostgreSQL."
        );
        assert_eq!(prompt(None, &["Tauri"]).unwrap(), "Terms that may come up: Tauri.");
        let many: Vec<String> = (0..30).map(|n| format!("t{n}")).collect();
        let many: Vec<&str> = many.iter().map(String::as_str).collect();
        assert!(prompt(None, &many).unwrap().ends_with("t19."));
        assert_eq!(prompt(Some(" "), &[]), None);
    }

    #[test]
    fn openrouter_keys_are_recognized() {
        assert!(is_openrouter_key("  sk-or-v1-abc\n"));
        assert!(!is_openrouter_key("sk-proj-abc"));
        assert!(!is_openrouter_key(""));
    }

    #[test]
    fn the_model_lookup_keeps_the_model_id_in_the_path() {
        assert_eq!(
            model_url("qwen/qwen3-asr-1.7b").as_str(),
            "https://openrouter.ai/api/v1/models/qwen/qwen3-asr-1.7b/endpoints"
        );
        assert_eq!(model_url("odd?model").as_str(), "https://openrouter.ai/api/v1/models/odd%3Fmodel/endpoints");
    }
}
