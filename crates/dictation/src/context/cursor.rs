use std::fmt;

use super::{MARGIN, remove_fence_tags};
use crate::terms::redact_private_text;
use crate::text::{first_chars, last_chars};

/// A short window of text around the insertion point, so the language model can match names,
/// terms and spelling. Sent only with the user's opt-in, and redacted.
#[derive(Clone, PartialEq, Eq)]
pub struct CursorText {
    before: String,
    after: String,
}

impl CursorText {
    /// Characters kept before the cursor.
    pub const BEFORE_LIMIT: usize = 400;
    /// Characters kept after the cursor.
    pub const AFTER_LIMIT: usize = 120;

    /// Redacts links, email addresses and secret-like words, and keeps the text nearest the
    /// cursor up to the limits. Given more than the limits, it also knows a secret that a limit
    /// cuts through. None when nothing but whitespace is left.
    pub fn new(before: &str, after: &str) -> Option<Self> {
        let before = clean(from_a_whole_word(before, Self::BEFORE_LIMIT + MARGIN));
        let before = last_chars(&before, Self::BEFORE_LIMIT).to_owned();
        let after = clean(first_chars(after, Self::AFTER_LIMIT + MARGIN));
        let after = first_chars(&after, Self::AFTER_LIMIT).to_owned();
        if before.trim().is_empty() && after.trim().is_empty() {
            return None;
        }
        Some(Self { before, after })
    }

    pub fn before(&self) -> &str {
        &self.before
    }

    pub fn after(&self) -> &str {
        &self.after
    }
}

/// The last `count` characters of `text`, without the word they cut through at their start, which
/// may be the end of a secret. Redacting shortens the text, so that word may end up near the cursor.
fn from_a_whole_word(text: &str, count: usize) -> &str {
    let tail = last_chars(text, count);
    if tail.len() == text.len() {
        return text;
    }
    // Without a space in reach it is Chinese, and the cut goes through no key.
    first_chars(tail, MARGIN).find(char::is_whitespace).map_or(tail, |space| &tail[space..])
}

/// Whitespace is kept: what touches the cursor matters for where the transcript goes.
fn clean(text: &str) -> String {
    remove_fence_tags(redact_private_text(text))
}

// Counts only, so text from the screen never reaches a log by accident.
impl fmt::Debug for CursorText {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("CursorText")
            .field("before_chars", &self.before.chars().count())
            .field("after_chars", &self.after.chars().count())
            .finish()
    }
}
