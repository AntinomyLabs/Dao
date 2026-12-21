//! Word lists from several sources merged into one: the hints for the language model's prompt
//! and the hints for speech recognition. Earlier sources win, case is ignored, and the list is
//! capped, since a long list makes services write words that were never said.

use std::collections::HashSet;

/// At most this many vocabulary hints go into the language model's prompt.
pub const VOCABULARY_HINT_LIMIT: usize = 20;

/// How many hints recognition gets unless the service takes fewer.
pub const RECOGNITION_HINT_LIMIT: usize = 80;

/// Hints for the language model: the user's dictionary, then words from the focused field.
pub fn vocabulary_hints(dictionary: &[String], focused: &[String]) -> Vec<String> {
    merge(dictionary.iter().chain(focused).map(String::as_str), VOCABULARY_HINT_LIMIT)
}

/// Hints for speech recognition, most important first: the user's dictionary, then words from
/// the focused field, then words from the front window.
pub fn recognition_hints(dictionary: &[String], focused: &[String], window: &[String], limit: usize) -> Vec<String> {
    merge(dictionary.iter().chain(focused).chain(window).map(String::as_str), limit)
}

/// The words in order, trimmed, without empty ones or a second spelling of one already taken.
fn merge<'a>(words: impl Iterator<Item = &'a str>, limit: usize) -> Vec<String> {
    let mut seen = HashSet::new();
    let mut merged = Vec::new();
    for word in words.map(str::trim).filter(|word| !word.is_empty()) {
        if merged.len() == limit {
            break;
        }
        if seen.insert(word.to_lowercase()) {
            merged.push(word.to_owned());
        }
    }
    merged
}
