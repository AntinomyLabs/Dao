//! What counts as an ordinary English word. The system's spell checker says so; it is the slow
//! part of the pass, and a Linux desktop may have none.

use std::cell::OnceCell;

/// Known to every spell checker: one that knows none of these is not there.
const PROBES: [&str; 3] = ["the", "to", "up"];

pub(super) struct Spelling<'a> {
    is_known_word: &'a dyn Fn(&str) -> bool,
    is_there: OnceCell<bool>,
}

impl<'a> Spelling<'a> {
    pub fn new(is_known_word: &'a dyn Fn(&str) -> bool) -> Self {
        Self { is_known_word, is_there: OnceCell::new() }
    }

    /// `word` is spelled right, whatever its casing.
    pub fn knows(&self, word: &str) -> bool {
        (self.is_known_word)(&word.to_ascii_lowercase())
    }

    /// `word` is an ordinary word, or there is no spell checker to tell that it is not.
    pub fn may_know(&self, word: &str) -> bool {
        self.knows(word) || !self.is_there()
    }

    fn is_there(&self) -> bool {
        *self.is_there.get_or_init(|| PROBES.iter().any(|word| (self.is_known_word)(word)))
    }
}

/// The commonest words that are also abbreviations somebody may have in their dictionary. A
/// spell checker is no help here: to it "api" and "sql" are words as well.
const EVERYDAY: &[&str] = &[
    "act", "add", "aid", "all", "am", "an", "and", "any", "are", "art", "as", "ask", "at", "back", "bad", "be", "bid",
    "big", "but", "by", "can", "car", "care", "case", "cat", "do", "does", "done", "eat", "end", "far", "fast", "few",
    "fit", "for", "get", "go", "good", "had", "has", "he", "help", "her", "here", "him", "his", "home", "how", "i",
    "if", "in", "is", "it", "its", "last", "let", "lot", "man", "map", "may", "me", "mine", "more", "my", "new", "no",
    "not", "now", "of", "off", "old", "on", "one", "or", "our", "out", "own", "pin", "plan", "put", "rest", "run",
    "safe", "say", "see", "set", "she", "so", "some", "star", "start", "step", "stop", "such", "than", "that", "the",
    "them", "then", "they", "this", "time", "to", "too", "try", "two", "up", "us", "use", "was", "way", "we", "well",
    "who", "why", "win", "with", "work", "yes", "you",
];

/// `word` is one of the commonest there are, and not written as an abbreviation.
pub(super) fn is_everyday(word: &str) -> bool {
    !super::known_terms::is_all_caps(word) && EVERYDAY.iter().any(|everyday| everyday.eq_ignore_ascii_case(word))
}
