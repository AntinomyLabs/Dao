//! What the language model is sent. To clean up a dictation: the one cleanup prompt and what is
//! known about where the user is dictating, as the system prompt; the transcript, fenced, as the
//! user message. To rewrite the text the user selected: the same with the rewrite prompt, and the
//! selection beside what they said to do with it.

pub mod templates;

use crate::FocusContext;

/// The user message: the transcript in the tags the prompt describes, then the output rule
/// again, since models weigh what they read last the most.
pub fn user_message(transcript: &str) -> String {
    format!("<transcript>{}</transcript>\n\nReturn only the cleaned text.", transcript.trim())
}

/// The user message of a rewrite: the selection, then the instruction as recognized. The tags are
/// taken out of neither: what the user selected must come back as it was.
pub fn rewrite_message(selected: &str, instruction: &str) -> String {
    format!(
        "<selected_text>\n{}\n</selected_text>\n\n<instruction>{}</instruction>\n\nReturn only the new text for the selection.",
        selected.trim(),
        instruction.trim(),
    )
}

/// The rewrite prompt, with the context of this one.
pub fn rewrite_prompt(context: &FocusContext) -> String {
    with_context(templates::REWRITE.trim(), Some(context))
}

/// The cleanup prompt, the user's own when they wrote one (`custom` not blank), followed by this
/// dictation's context when there is any.
pub fn system_prompt(custom: &str, context: Option<&FocusContext>) -> String {
    let base = if custom.trim().is_empty() { templates::DICTATE.trim() } else { custom.trim() };
    with_context(base, context)
}

fn with_context(base: &str, context: Option<&FocusContext>) -> String {
    match context.and_then(FocusContext::prompt_section) {
        Some(section) => format!("{base}\n\n{section}"),
        None => base.to_owned(),
    }
}
