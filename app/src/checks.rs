//! The "Check" buttons in Settings: verify a key or a model setting without dictating.

use std::time::Duration;

use cloud::llm::{ChatClient, ChatRequest};
use cloud::transcription::{OpenAiTranscriber, OpenRouterTranscriber};
use dictation::check;

use crate::keys::KeyName;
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
        max_output_tokens: check::max_output_tokens(sample),
        timeout: Duration::from_secs_f64(settings.llm_timeout_seconds.max(5.0)),
    };
    ChatClient::new(settings.llm_service(), &settings.llm_base_url, &settings.llm_key()?)
        .and_then(|client| client.send(&request))
        .map_err(|error| error.to_string())
        .and_then(|completion| {
            // by the rules a dictation goes by, so that "it works" means it will
            let output = check::normalize_model_output(&completion.text, sample);
            match check::rejection_reason(sample, &output, completion.finish_reason.as_deref(), &[], "") {
                None => Ok(format!("{sample} → {output}")),
                Some(reason) => Err(format!("answer not used: {}", reason.as_str())),
            }
        })
}

/// An empty `Ok`: that it works is all there is to say, and the window has its own words for it.
pub fn recognition_key(provider: RecognitionProvider, settings: &Settings) -> Result<String, String> {
    let works = match provider {
        RecognitionProvider::Local => Ok(()),
        RecognitionProvider::Apple => speech::apple::prepare(settings.language).map_err(|error| error.to_string()),
        RecognitionProvider::Openai => {
            OpenAiTranscriber { api_key: settings.key(KeyName::Openai)?, model: settings.open_ai_model.clone() }
                .check_key()
                .map(drop)
        }
        RecognitionProvider::Openrouter => {
            OpenRouterTranscriber { api_key: settings.openrouter_key()?, model: settings.open_router_model.clone() }
                .check_key()
                .map(drop)
        }
    };
    works.map(|()| String::new())
}
