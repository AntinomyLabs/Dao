//! What the language model is sent: the one cleanup prompt and what is known about where the
//! user is dictating, as the system prompt; the transcript, fenced, as the user message.

pub mod templates;

use crate::FocusContext;

/// The user message: the transcript in the tags the prompt describes, then the output rule
/// again, since models weigh what they read last the most.
pub fn user_message(transcript: &str) -> String {
    format!("<transcript>{}</transcript>\n\nReturn only the cleaned text.", transcript.trim())
}

/// The cleanup prompt, the user's own when they wrote one (`custom` not blank), followed by this
/// dictation's context when there is any.
pub fn system_prompt(custom: &str, context: Option<&FocusContext>) -> String {
    let base = if custom.trim().is_empty() { templates::DICTATE.trim() } else { custom.trim() };
    match context.and_then(FocusContext::prompt_section) {
        Some(section) => format!("{base}\n\n{section}"),
        None => base.to_owned(),
    }
}
