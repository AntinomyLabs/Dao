//! The local spelling pass: fixes near-miss spellings of known terms after recognition, on this
//! computer.
//!
//! Some recognizers ignore hints, so without this pass dictionary terms, style terms and words
//! read from the screen would only matter with a language model. It is deliberately
//! conservative: it only touches Latin-script words, and only rewrites a word that is a close
//! match for a term (same first letter, small edit distance) and is not a correctly spelled
//! English word on its own, so "radios" never becomes "Redis". Dictionary terms are the
//! exception for casing: the user added them on purpose, so "slack" becomes "Slack" when "Slack"
//! is in the dictionary, but not when it was only seen on screen.

mod known_terms;
mod matching;

use std::borrow::Cow;
use std::ops::Range;
use std::sync::LazyLock;

use regex::{Match, Regex};

use known_terms::KnownTerms;

/// A Latin-script word as recognizers write it, with digits and `+` or `#` (C++, C#) inside.
static WORD: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"[A-Za-z][A-Za-z0-9+#]*").expect("valid pattern"));

/// The text after the spelling pass.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Corrected {
    pub text: String,
    /// How many words were rewritten; a split name joined back counts once.
    pub corrections: usize,
}

/// Fixes spellings in `text` of the user's dictionary terms (`user_terms`) and of other known
/// terms (`terms`: words read from the screen). The user's spelling
/// wins when both have a term. `is_known_word` says whether a lowercase word is correctly spelled
/// English; the system's spell checker supplies it, and it is asked only about words that have a
/// close term.
pub fn correct(text: &str, user_terms: &[&str], terms: &[&str], is_known_word: impl Fn(&str) -> bool) -> Corrected {
    let known = KnownTerms::new(user_terms, terms);
    if known.is_empty() {
        return Corrected { text: text.to_owned(), corrections: 0 };
    }
    let words: Vec<Match> = WORD.find_iter(text).collect();
    let mut replacements: Vec<(Range<usize>, Cow<str>)> = Vec::new();
    let mut index = 0;
    while let Some(word) = words.get(index) {
        // Recognizers often split compound names: "type script" -> "TypeScript".
        if let Some(next) = words.get(index + 1) {
            let gap = &text[word.end()..next.start()];
            if let Some(term) = matching::joined_term(word.as_str(), next.as_str(), gap, &known, &is_known_word) {
                replacements.push((word.start()..next.end(), Cow::Borrowed(term)));
                index += 2;
                continue;
            }
        }
        if let Some(replacement) = matching::word_replacement(word.as_str(), &known, &is_known_word)
            && replacement != word.as_str()
        {
            replacements.push((word.range(), replacement));
        }
        index += 1;
    }
    Corrected { text: splice(text, &replacements), corrections: replacements.len() }
}

/// Writes each form the user taught the dictionary as its term: `pairs` holds (heard, written),
/// e.g. ("polerceco", "PostgreSQL"). Exact matches only, ignoring ASCII case, and never part of
/// a longer Latin word, so nothing is guessed. Longer heard forms win where two overlap.
pub fn replace_heard(text: &str, pairs: &[(&str, &str)]) -> Corrected {
    let mut pairs: Vec<&(&str, &str)> = pairs.iter().filter(|(heard, _)| !heard.trim().is_empty()).collect();
    pairs.sort_by_key(|(heard, _)| std::cmp::Reverse(heard.len()));
    let mut replacements: Vec<(Range<usize>, Cow<str>)> = Vec::new();
    for &&(heard, written) in &pairs {
        let mut from = 0;
        while let Some(found) = find_ignoring_ascii_case(&text.as_bytes()[from..], heard.as_bytes()) {
            let range = from + found..from + found + heard.len();
            from = range.end;
            let taken = replacements.iter().any(|(other, _)| other.start < range.end && range.start < other.end);
            if !taken && stands_alone(text, &range) {
                replacements.push((range, Cow::Borrowed(written)));
            }
        }
    }
    replacements.sort_by_key(|(range, _)| range.start);
    Corrected { text: splice(text, &replacements), corrections: replacements.len() }
}

/// Where `needle` first occurs in `haystack`, ignoring ASCII case. Such a match can only start
/// on a character boundary: no UTF-8 byte that starts a character continues one.
fn find_ignoring_ascii_case(haystack: &[u8], needle: &[u8]) -> Option<usize> {
    haystack.windows(needle.len()).position(|window| window.eq_ignore_ascii_case(needle))
}

/// `range` is not the start or end of a longer Latin word.
fn stands_alone(text: &str, range: &Range<usize>) -> bool {
    let joins = |a: Option<char>, b: Option<char>| {
        a.zip(b).is_some_and(|(a, b)| a.is_ascii_alphanumeric() && b.is_ascii_alphanumeric())
    };
    let inside = &text[range.clone()];
    !joins(text[..range.start].chars().next_back(), inside.chars().next())
        && !joins(inside.chars().next_back(), text[range.end..].chars().next())
}

/// `text` with each range, in order, replaced.
fn splice(text: &str, replacements: &[(Range<usize>, Cow<str>)]) -> String {
    let mut spliced = String::with_capacity(text.len());
    let mut copied = 0;
    for (range, replacement) in replacements {
        spliced.push_str(&text[copied..range.start]);
        spliced.push_str(replacement);
        copied = range.end;
    }
    spliced.push_str(&text[copied..]);
    spliced
}
