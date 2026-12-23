use std::collections::HashSet;
use std::fmt;

use super::{MARGIN, remove_fence_tags};
use crate::terms::redact_private_text;
use crate::text::first_chars;

/// Text from the window the user is dictating into (a chat thread, a page, a document), so the
/// language model can match names and fill in one the user cannot recall. Sent only with the
/// user's opt-in, and redacted.
#[derive(Clone, PartialEq, Eq)]
pub struct WindowText {
    title: Option<String>,
    text: String,
}

impl WindowText {
    /// Characters of text kept.
    pub const LIMIT: usize = 4_000;
    /// Characters of the title kept.
    pub const TITLE_LIMIT: usize = 200;

    /// Keeps `texts` in the order the window was read, each once, redacts links, email addresses
    /// and secret-like words, and cuts the rest to the limit. None when nothing useful is left.
    pub fn new(title: Option<&str>, texts: &[String]) -> Option<Self> {
        let mut seen = HashSet::new();
        let mut kept = Vec::new();
        let mut characters = 0;
        for text in texts.iter().map(|text| text.trim()) {
            if characters >= Self::LIMIT + MARGIN {
                break;
            }
            if text.is_empty() || !seen.insert(text) {
                continue;
            }
            let clipped = first_chars(text, Self::LIMIT + MARGIN - characters);
            characters += clipped.chars().count();
            kept.push(clipped);
        }
        let text = clean(&kept.join("\n"), Self::LIMIT);
        if text.is_empty() {
            return None;
        }
        let title = title.map(|title| clean(title, Self::TITLE_LIMIT)).filter(|title| !title.is_empty());
        Some(Self { title, text })
    }

    pub fn title(&self) -> Option<&str> {
        self.title.as_deref()
    }

    pub fn text(&self) -> &str {
        &self.text
    }
}

/// Redacted, without fence tags or surrounding whitespace, and at most `limit` characters.
fn clean(text: &str, limit: usize) -> String {
    let text = remove_fence_tags(redact_private_text(text));
    first_chars(text.trim(), limit).to_owned()
}

// Counts only, so text from the screen never reaches a log by accident.
impl fmt::Debug for WindowText {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("WindowText")
            .field("has_title", &self.title.is_some())
            .field("text_chars", &self.text.chars().count())
            .finish()
    }
}
