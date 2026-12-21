//! Matching a recognized word, or two pieces of one, to a known term.
//!
//! The spell checker is asked last, only about words that have a close term, since it is the
//! slow part.

use std::borrow::Cow;
use std::sync::LazyLock;

use regex::Regex;

use super::known_terms::{KnownTerms, Term, has_distinctive_casing, key};
use crate::text::edit_distance;

/// Shorter words are only fixed when they match a term exactly.
const MIN_FUZZY_LENGTH: usize = 4;

/// A joined two-piece match must hit a long term: short terms would match random fragments.
const MIN_JOINED_TERM_LENGTH: usize = 8;

/// Between two pieces of one split name: a space, or a single Han character the recognizer heard
/// in the middle ("Elegan的 Visper" for "ElegantWhisper"), optionally with spaces.
static SPLIT_GAP: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^ ?[\x{4E00}-\x{9FFF}]? ?$").expect("valid pattern"));

/// The spelling `word` should have, if a term matches it.
pub(super) fn word_replacement<'a>(
    word: &str,
    terms: &KnownTerms<'a>,
    is_known_word: &dyn Fn(&str) -> bool,
) -> Option<Cow<'a, str>> {
    let word_key = key(word);
    let is_known = || is_known_word(&word.to_ascii_lowercase());
    if let Some(term) = terms.exact(&word_key) {
        // Casing fixes on ordinary English words ("python", "cursor") are left alone unless the
        // term's casing is distinctive, or the user put the term in their dictionary.
        let fix = term.is_user_term || has_distinctive_casing(term.canonical) || !is_known();
        return fix.then_some(Cow::Borrowed(term.canonical));
    }
    let candidate = if let Some(term) = word_key.strip_suffix('s').and_then(|stem| terms.exact(stem)) {
        Cow::Owned(format!("{}s", term.canonical))
    } else if word_key.len() >= MIN_FUZZY_LENGTH {
        let allowed = |distance: usize, longest: usize| {
            distance <= if longest <= 5 { 1 } else { 2 } && distance * 100 <= longest * 34
        };
        Cow::Borrowed(closest(&word_key, terms, MIN_FUZZY_LENGTH, allowed)?.canonical)
    } else {
        return None;
    };
    // A correctly spelled English word is never rewritten: "radios" stays.
    (!is_known()).then_some(candidate)
}

/// The term that `first` and `second`, recognized as two words with `gap` between them, are the
/// pieces of.
pub(super) fn joined_term<'a>(
    first: &str,
    second: &str,
    gap: &str,
    terms: &KnownTerms<'a>,
    is_known_word: &dyn Fn(&str) -> bool,
) -> Option<&'a str> {
    let joined = key(first) + &key(second);
    if gap == " "
        && let Some(term) = terms.exact(&joined)
    {
        return Some(term.canonical);
    }
    // Fuzzy joins only when the gap is tiny and neither piece is a real word on its own.
    if gap.is_empty() || !SPLIT_GAP.is_match(gap) {
        return None;
    }
    let allowed = |distance: usize, longest: usize| distance <= 3 && distance * 4 <= longest;
    let term = closest(&joined, terms, MIN_JOINED_TERM_LENGTH, allowed)?;
    let either_known = is_known_word(&first.to_ascii_lowercase()) || is_known_word(&second.to_ascii_lowercase());
    (!either_known).then_some(term.canonical)
}

/// The one term closest to `word_key` among those at least `min_length` long, with the same first
/// letter and a length within two, whose distance `allowed` accepts. None when two terms are
/// equally close, since then there is no telling which was said.
fn closest<'t, 'a>(
    word_key: &str,
    terms: &'t KnownTerms<'a>,
    min_length: usize,
    allowed: impl Fn(usize, usize) -> bool,
) -> Option<&'t Term<'a>> {
    let mut best: Option<(&Term<'a>, usize)> = None;
    let mut tied = false;
    for (term_key, term) in terms.iter() {
        if term_key.len() < min_length
            || term_key.as_bytes().first() != word_key.as_bytes().first()
            || term_key.len().abs_diff(word_key.len()) > 2
        {
            continue;
        }
        let distance = edit_distance(term_key.as_bytes(), word_key.as_bytes());
        if !allowed(distance, term_key.len().max(word_key.len())) {
            continue;
        }
        match best {
            Some((_, best_distance)) if distance > best_distance => {}
            Some((_, best_distance)) if distance == best_distance => tied = true,
            _ => {
                best = Some((term, distance));
                tied = false;
            }
        }
    }
    if tied { None } else { best.map(|(term, _)| term) }
}
