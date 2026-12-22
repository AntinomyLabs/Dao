//! Changing the text the user selected the way they say: "politer", "in English", "Friday, not
//! Thursday". What they say is recorded and recognized like a dictation; the rest is here.

use std::time::Duration;

use cloud::llm::ChatRequest;
use dictation::{AppCategory, FocusContext, check, prompt};
use platform::focus;
use platform::insert::{self, InsertOutcome, NoSelection, Selection};

use super::language_model;
use super::message::{Message, Step};
use crate::settings::Settings;

/// The user waits for this one on purpose, so it gets longer than a cleanup: this, and as much
/// again for every so many characters selected.
const PATIENCE: Duration = Duration::from_secs(20);
const PATIENCE_PER_CHARACTER: Duration = Duration::from_millis(10);

/// The text to change.
pub(super) enum Subject {
    /// What the user selected in some app.
    Selected(Selection),
    /// The sample of the walkthrough, whose page shows itself what becomes of it.
    Practice(String),
}

impl Subject {
    pub fn text(&self) -> &str {
        match self {
            Subject::Selected(selection) => &selection.text,
            Subject::Practice(sample) => sample,
        }
    }
}

/// The text to rewrite, or what to tell the user instead of listening: nothing can come of it
/// without a selection and a language model, and they should not have to speak first to hear so.
/// `practice`: the walkthrough's sample, which counts as selected while 道 itself is in front.
pub(super) fn subject(settings: &Settings, practice: Option<String>) -> Result<Subject, Message> {
    let subject = match focus::focused_target() {
        Some(target) if target.is_own_app() => practice.map(Subject::Practice).ok_or(NoSelection::Nothing),
        Some(target) => insert::selection(&target).map(Subject::Selected),
        None => Err(NoSelection::Nothing),
    };
    let subject = subject.map_err(|none| {
        Message::plain(match none {
            NoSelection::Nothing => Step::NothingSelected,
            NoSelection::TooLong => Step::SelectionTooLong,
        })
    })?;
    language_model::client(settings).map_err(|reason| Message::new(Step::Rewrite, &reason))?;
    Ok(subject)
}

/// `selected` as `instruction` says it should be. An error is a reason for [`super::Why::of`].
pub(super) fn run(
    settings: &Settings,
    context: &FocusContext,
    selected: &str,
    instruction: &str,
) -> Result<String, String> {
    let characters = u32::try_from(selected.chars().count()).unwrap_or(u32::MAX);
    let request = ChatRequest {
        model: &settings.llm_model,
        system_prompt: &prompt::rewrite_prompt(context),
        user_text: &prompt::rewrite_message(selected, instruction),
        max_output_tokens: check::max_rewrite_tokens(selected),
        timeout: PATIENCE + PATIENCE_PER_CHARACTER * characters,
    };
    let completion = language_model::client(settings)?.send(&request).map_err(|error| error.to_string())?;
    check::rewritten(selected, &completion.text, completion.finish_reason.as_deref())
        .map_err(|reason| format!("answer not used: {}", reason.as_str()))
}

/// Puts `text` where the subject was selected. In a terminal that is what programs wrote, and a
/// paste would go to the prompt instead.
pub(super) fn replace(settings: &Settings, app_id: &str, subject: &Subject, text: &str) -> InsertOutcome {
    let keep = settings.keep_clipboard_without_target;
    match subject {
        Subject::Practice(_) => InsertOutcome::Inserted,
        Subject::Selected(_) if AppCategory::from_app_id(app_id) == Some(AppCategory::Terminal) => {
            insert::insert_text(text, None, keep)
        }
        Subject::Selected(selection) => insert::replace_selection(selection, text, keep),
    }
}
