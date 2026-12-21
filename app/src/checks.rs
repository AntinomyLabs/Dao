//! The "Check" buttons in Settings: verify a key or a model setting without dictating.

use std::time::Duration;

use cloud::llm::{ChatClient, ChatRequest};
use cloud::transcription::{OpenAiTranscriber, OpenRouterTranscriber};

use crate::keys::{self, KeyName};
use crate::settings::{RecognitionProvider, Settings};

/// Sends one short sentence through the language model with the current settings and shows
/// what came back.
pub fn language_model(settings: &Settings) -> Result<String, String> {
    let sample = "我想用配森解析杰森文件";
    let system_prompt = dictation::prompt::system_prompt(&settings.dictate_prompt, None);
    let request = ChatRequest {
        model: &settings.llm_model,
        system_prompt: &system_prompt,
        user_text: &dictation::prompt::user_message(sample),
        max_output_tokens: dictation::check::max_output_tokens(sample),
        timeout: Duration::from_secs_f64(settings.llm_timeout_seconds.max(5.0)),
    };
    ChatClient::new(settings.llm_service(), &settings.llm_base_url, &settings.llm_key())
        .and_then(|client| client.send(&request))
        .map(|completion| format!("{sample} → {}", completion.text.trim()))
        .map_err(|error| error.to_string())
}

pub fn recognition_key(provider: RecognitionProvider, settings: &Settings) -> Result<String, String> {
    match provider {
        RecognitionProvider::Local => Ok("No key needed".into()),
        RecognitionProvider::Apple => speech::apple::prepare(settings.language)
            .map(|()| "Apple's recognizer is ready".into())
            .map_err(|error| error.to_string()),
        RecognitionProvider::Openai => {
            OpenAiTranscriber { api_key: keys::get(KeyName::Openai), model: settings.open_ai_model.clone() }.check_key()
        }
        RecognitionProvider::Openrouter => {
            OpenRouterTranscriber { api_key: settings.openrouter_key(), model: settings.open_router_model.clone() }
                .check_key()
        }
    }
}
