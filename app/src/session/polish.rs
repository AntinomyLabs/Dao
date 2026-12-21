//! The optional language model step, Dictate. Its output is checked by the rules in
//! `dictation::check` before it may replace what was recognized.

use std::time::Duration;

use cloud::llm::{ChatClient, ChatRequest};
use dictation::FocusContext;
use dictation::check;

use super::message::{Message, Step};
use crate::settings::Settings;

pub(super) struct Polished {
    pub text: String,
    /// Why the model did not run; the text is then as recognized.
    pub warning: Option<Message>,
}

pub(super) fn run(settings: &Settings, context: &FocusContext, text: &str) -> Polished {
    let unchanged = |warning: Option<Message>| Polished { text: text.to_owned(), warning };
    let skipped = |reason: &str| unchanged(Some(Message::new(Step::Cleanup, reason)));
    if check::should_skip_model(text) {
        return unchanged(None);
    }
    if settings.llm_is_online() && !settings.cloud_notice_accepted {
        return skipped("read the note on online services in Settings first");
    }
    let api_key = match settings.llm_key() {
        Ok(key) => key,
        Err(refused) => return skipped(&refused),
    };
    if api_key.is_empty() && settings.llm_service().needs_key {
        return skipped("no API key");
    }

    let timeout = Duration::from_secs_f64(settings.llm_timeout_seconds.max(1.0));
    let system_prompt = dictation::prompt::system_prompt(&settings.dictate_prompt, Some(context));
    let request = ChatRequest {
        model: &settings.llm_model,
        system_prompt: &system_prompt,
        user_text: &dictation::prompt::user_message(text),
        max_output_tokens: check::max_output_tokens(text),
        timeout,
    };
    let sent = ChatClient::new(settings.llm_service(), &settings.llm_base_url, &api_key)
        .and_then(|client| client.send(&request));
    match sent {
        Ok(completion) => {
            let output = check::normalize_model_output(&completion.text, text);
            let protected = check::protected_terms(text, &context.terms);
            let screen = context.screen_text();
            match check::rejection_reason(text, &output, completion.finish_reason.as_deref(), &protected, &screen) {
                None => Polished { text: output, warning: None },
                Some(reason) => {
                    log::info!("model output rejected: {}", reason.as_str());
                    // said, or a model that never manages would look as if it had nothing to do
                    skipped(&format!("answer not used: {}", reason.as_str()))
                }
            }
        }
        // either way the text goes in as recognized, and the capsule says why
        Err(error) => {
            log::info!("cleanup skipped: {error}");
            skipped(&error.to_string())
        }
    }
}
