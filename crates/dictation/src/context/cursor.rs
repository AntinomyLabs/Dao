use std::fmt;

use super::remove_fence_tags;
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

    /// Keeps the text nearest the cursor up to the limits and redacts links, email addresses and
    /// secret-like words. None when nothing but whitespace is left.
    pub fn new(before: &str, after: &str) -> Option<Self> {
        let before = clean(last_chars(before, Self::BEFORE_LIMIT));
        let after = clean(first_chars(after, Self::AFTER_LIMIT));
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
