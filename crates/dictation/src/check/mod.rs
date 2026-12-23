//! Checks on the language model's output before it replaces what was recognized. A rejected
//! output is dropped and the recognized text is inserted as it was, so a model that rambles,
//! answers, translates or invents never reaches the user's document. A rewrite, which is asked to
//! do just that, has a check of its own ([`rewritten`]).

mod additions;
mod answers;
mod dictate;
mod kept;
mod output;
mod rewrite;
mod said;
mod thinking;
mod translated;
mod units;

pub use output::normalize_model_output;
pub use rewrite::rewritten;

/// Text of this many units (words, or CJK characters) or fewer goes in as recognized: there is
/// nothing to clean in two or three words, and the round trip would only add delay.
pub const MIN_UNITS: usize = 3;

/// Why an output was not used.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Rejection {
    /// Nothing but whitespace.
    Empty,
    /// Much longer than what was said.
    TooLong,
    /// Chinese came back as something else: translated.
    LanguageChanged,
    /// Cut off at the output limit.
    FinishLength,
    /// Stopped before its end for another reason: a filter, an error.
    Unfinished,
    /// Many words that were never spoken.
    AddedContent,
    /// Replied to the dictation instead of cleaning it ("Sure, here is…").
    Answered,
    /// Hardly anything of what was said is in it.
    LeftOut,
    /// A known term that was spoken is missing.
    DroppedTerm,
}

impl Rejection {
    /// A stable name for logs.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Empty => "empty",
            Self::TooLong => "tooLong",
            Self::LanguageChanged => "languageChanged",
            Self::FinishLength => "finishLength",
            Self::Unfinished => "unfinished",
            Self::AddedContent => "addedContent",
            Self::Answered => "answered",
            Self::LeftOut => "leftOut",
            Self::DroppedTerm => "droppedTerm",
        }
    }
}

/// The reasons to finish that say the text was cut off at the limit, in lowercase.
const AT_THE_LIMIT: &[&str] = &["length", "max_tokens", "max_output_tokens", "model_length"];

/// The ones that say it stopped for something else. Any other means the end was reached: services
/// have many names for that ("stop", "eos", "end_turn").
const STOPPED: &[&str] = &[
    "content_filter",
    "safety",
    "recitation",
    "prohibited_content",
    "blocklist",
    "refusal",
    "error",
    "abort",
    "cancelled",
    "canceled",
    "insufficient_system_resource",
];

/// Why the service says that its answer is only the beginning of one, if it does.
fn unfinished(finish_reason: Option<&str>) -> Option<Rejection> {
    let is = |reasons: &[&str]| {
        finish_reason.is_some_and(|given| reasons.iter().any(|reason| reason.eq_ignore_ascii_case(given.trim())))
    };
    if is(AT_THE_LIMIT) { Some(Rejection::FinishLength) } else { is(STOPPED).then_some(Rejection::Unfinished) }
}

/// Why `corrected` (already through [`normalize_model_output`]) must not replace `original`, or
/// None when it may. `finish_reason` is the provider's ("length" when cut off).
/// See [`protected_terms`] and [`crate::FocusContext::screen_text`] for the last two.
pub fn rejection_reason(
    original: &str,
    corrected: &str,
    finish_reason: Option<&str>,
    protected_terms: &[&str],
    screen_text: &str,
) -> Option<Rejection> {
    if let Some(rejection) = unfinished(finish_reason) {
        return Some(rejection);
    }
    let original = original.trim();
    let corrected = corrected.trim();
    if corrected.is_empty() {
        return Some(Rejection::Empty);
    }
    if units::contains_han(original)
        && !units::contains_han(corrected)
        && translated::is_translated(original, corrected)
    {
        return Some(Rejection::LanguageChanged);
    }
    dictate::rejection(original, corrected, protected_terms, screen_text)
}

/// The vocabulary hints that were actually spoken: the output must keep each of them.
pub fn protected_terms<'a>(transcript: &str, hints: &'a [String]) -> Vec<&'a str> {
    let transcript = transcript.to_lowercase();
    hints.iter().filter(|hint| dictate::has_term(&transcript, &hint.to_lowercase())).map(String::as_str).collect()
}

/// The output budget for a transcript. It depends on the transcript alone: the system prompt
/// has its own cost and must not inflate the answer's. There is no room in it to think: the
/// services are told not to, and a model that does anyway takes longer than a dictation waits.
pub fn max_output_tokens(text: &str) -> u32 {
    let budget = text.chars().count().saturating_mul(4).clamp(192, 4096);
    u32::try_from(budget).unwrap_or(4096)
}

/// The output budget for a rewrite: a translation takes more room than its original, and a short
/// note can become a letter.
pub fn max_rewrite_tokens(selected: &str) -> u32 {
    let budget = selected.chars().count().saturating_mul(3).saturating_add(1024).min(8192);
    u32::try_from(budget).unwrap_or(8192)
}

/// Whether to insert the text as recognized without asking the model: there are no more than
/// [`MIN_UNITS`] units.
pub fn should_skip_model(text: &str) -> bool {
    units::spoken_units(text.trim()).len() <= MIN_UNITS
}
