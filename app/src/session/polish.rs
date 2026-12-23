//! The optional language model step, Dictate. Its output is checked by the rules in
//! `dictation::check` before it may replace what was recognized.

use std::time::Duration;

use cloud::llm::ChatRequest;
use dictation::FocusContext;
use dictation::check::{self, Rejection};

use super::language_model;
use super::message::{Message, Step};
use crate::settings::Settings;

pub(super) struct Polished {
    pub text: String,
    /// Why the model did not run; the text is then as recognized.
    pub warning: Option<Message>,
}

pub(super) fn run(settings: &Settings, context: &FocusContext, text: &str) -> Polished {
    let unchanged = |warning: Option<Message>| Polished { text: text.to_owned(), warning };
    let skipped = |reason: &str| {
        let message = Message::new(Step::Cleanup, reason);
        log::info!("cleanup skipped: {}", message.why.in_log());
        unchanged(Some(message))
    };
    if check::should_skip_model(text) {
        return unchanged(None);
    }
    let client = match language_model::client(settings) {
        Ok(client) => client,
        Err(reason) => return skipped(&reason),
    };

    let timeout = Duration::from_secs_f64(settings.llm_timeout_seconds.max(1.0));
    let system_prompt = dictation::prompt::system_prompt(&settings.dictate_prompt, Some(context));
    let request = ChatRequest {
        model: &settings.llm_model,
        system_prompt: &system_prompt,
        user_text: &dictation::prompt::user_message(text),
        max_output_tokens: check::max_output_tokens(text),
        timeout,
    };
    match client.send(&request) {
        Ok(completion) => {
            let output = check::normalize_model_output(&completion.text, text);
            let protected = check::protected_terms(text, &context.terms);
            let screen = context.screen_text();
            let rejection =
                check::rejection_reason(text, &output, completion.finish_reason.as_deref(), &protected, &screen);
            match rejection.filter(|&rejection| is_reason_enough(rejection, &settings.dictate_prompt)) {
                None => Polished { text: output, warning: None },
                Some(reason) => {
                    log::info!("model output rejected: {}", reason.as_str());
                    // said, or a model that never manages would look as if it had nothing to do
                    skipped(&format!("answer not used: {}", reason.as_str()))
                }
            }
        }
        // either way the text goes in as recognized, and the capsule says why
        Err(error) => skipped(&error.to_string()),
    }
}

/// A prompt of the user's own may ask for a summary, which leaves out most of what was said.
fn is_reason_enough(rejection: Rejection, own_prompt: &str) -> bool {
    rejection != Rejection::LeftOut || own_prompt.trim().is_empty()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_users_own_prompt_may_ask_for_a_summary() {
        assert!(is_reason_enough(Rejection::LeftOut, " "));
        assert!(!is_reason_enough(Rejection::LeftOut, "Sum it up in one sentence."));
        assert!(is_reason_enough(Rejection::Answered, "Sum it up in one sentence."));
    }
}
