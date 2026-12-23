//! Matching a recognized word, or two pieces of one, to a known term.
//!
//! Words from the screen are only guesses at what was said, and recognition is usually right, so
//! they correct a word only when it cannot be another name: "Vite" is not a misheard "Vitest",
//! nor "Qwen3" an unfinished "Qwen3.8". Terms from the user's dictionary go further. The spell
//! checker is asked last, only about words that have a close term, since it is the slow part.

use std::borrow::Cow;
use std::sync::LazyLock;

use regex::Regex;

use super::known_terms::{KnownTerms, Term, has_distinctive_casing, is_all_caps, is_split_name, key};
use super::spelling::{Spelling, is_everyday};
use crate::text::edit_distance;

/// Shorter words are only fixed when they match a dictionary term exactly.
const MIN_FUZZY_LENGTH: usize = 4;

/// The same for words from the screen, and for a word recognized as a name whatever the term is
/// from. Names of five letters and fewer are too often one letter apart: Groq and Grok, Deno and
/// Demo, Chen and Cheng.
const MIN_FUZZY_NAME_LENGTH: usize = 6;

/// A joined two-piece match must hit a long term: short terms would match random fragments.
const MIN_JOINED_TERM_LENGTH: usize = 8;

/// Between two pieces of one split name: a space, or a single Han character the recognizer heard
/// in the middle ("Elegan的 Visper" for "ElegantWhisper"), optionally with spaces.
static SPLIT_GAP: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^ ?[\x{4E00}-\x{9FFF}]? ?$").expect("valid pattern"));

/// The spelling `word` should have, if a term matches it.
pub(super) fn word_replacement<'a>(word: &str, terms: &KnownTerms<'a>, spelling: &Spelling) -> Option<Cow<'a, str>> {
    let word_key = key(word);
    if let Some(term) = terms.exact(&word_key) {
        // The user put it in their dictionary like this. But "US" there is not every "us".
        let is_taken = match term.is_user_term {
            true => !(is_all_caps(term.canonical) && is_everyday(word)),
            false => takes_casing(word, term, spelling),
        };
        return is_taken.then_some(Cow::Borrowed(term.canonical));
    }
    // "APIs" is as good as "API", and "HTTPS" is not a plural. Nor is "does" one of "Doe", so a
    // term from the dictionary goes no further here than one from the screen.
    let singular = word_key.strip_suffix('s').and_then(|stem| terms.exact(stem));
    if let Some(term) = singular.filter(|term| !is_all_caps(term.canonical)) {
        return takes_casing(word, term, spelling).then(|| Cow::Owned(format!("{}s", term.canonical)));
    }
    if word_key.len() < MIN_FUZZY_LENGTH {
        return None;
    }
    let allowed = |term: &Term, distance: usize, longest: usize| {
        let near = distance <= if longest <= 5 { 1 } else { 2 } && distance * 100 <= longest * 34;
        // A word written like a name most likely is that name: "OpenAI" is not "OpenAPI".
        let other_name = has_distinctive_casing(word);
        let is_capitalized = word.starts_with(|c: char| c.is_ascii_uppercase());
        let min_length = match (term.is_user_term, other_name) {
            (true, false) if is_capitalized => MIN_FUZZY_NAME_LENGTH,
            (true, false) => MIN_FUZZY_LENGTH,
            (true, true) => MIN_JOINED_TERM_LENGTH,
            (false, false) => MIN_FUZZY_NAME_LENGTH,
            (false, true) => return false,
        };
        near && word_key.len() >= min_length
    };
    let term = closest(&word_key, terms, MIN_FUZZY_LENGTH, allowed)?;
    // A correctly spelled English word is never rewritten: "radios" stays. Nor is a name turned
    // into an ordinary word that happens to be on screen: "Claude" is not "Cloud".
    let is_ordinary = || !term.is_user_term && spelling.knows(term.canonical);
    (!spelling.knows(word) && !is_ordinary()).then_some(Cow::Borrowed(term.canonical))
}

/// Whether `word` is to be written as `term` is on screen, which it matches but for casing and
/// separators.
fn takes_casing(word: &str, term: &Term, spelling: &Spelling) -> bool {
    // A screen often shows a name in lowercase (a path, a command) or in capitals (a heading).
    let cased = term.canonical.bytes().any(|b| b.is_ascii_uppercase());
    if !cased || has_distinctive_casing(word) {
        return false;
    }
    // Ordinary English words ("python", "cursor", "error") are left alone unless the casing on
    // screen is one no ordinary word has.
    (has_distinctive_casing(term.canonical) && !is_all_caps(term.canonical)) || !spelling.may_know(word)
}

/// The term that `first` and `second`, recognized as two words with `gap` between them, are the
/// pieces of.
pub(super) fn joined_term<'a>(
    first: &str,
    second: &str,
    gap: &str,
    terms: &KnownTerms<'a>,
    spelling: &Spelling,
) -> Option<&'a str> {
    let joined = key(first) + &key(second);
    if gap == " "
        && let Some(term) = terms.exact(&joined)
    {
        // "code review" is two words, whatever "code-review", "REVIEW", `codeReview` or
        // `CodeReview` is on screen; "type script" is TypeScript.
        let is_name = is_one_word(term) && !is_all_caps(term.canonical);
        let identifier = term.canonical.starts_with(|c: char| c.is_ascii_lowercase());
        let two_words = || spelling.may_know(first) && spelling.may_know(second);
        let joins = term.is_user_term || (is_name && ((!identifier && is_split_name(&joined)) || !two_words()));
        return joins.then_some(term.canonical);
    }
    // Fuzzy joins only when the gap is tiny and neither piece is a real word on its own.
    if gap.is_empty() || !SPLIT_GAP.is_match(gap) {
        return None;
    }
    let allowed = |term: &Term, distance: usize, longest: usize| {
        // Spelled right on both sides of a Han character, they are two names: "OpenAI的SDK".
        distance > 0 && distance <= 3 && distance * 4 <= longest && (term.is_user_term || is_one_word(term))
    };
    let term = closest(&joined, terms, MIN_JOINED_TERM_LENGTH, allowed)?;
    (!spelling.knows(first) && !spelling.knows(second)).then_some(term.canonical)
}

fn is_one_word(term: &Term) -> bool {
    term.canonical.bytes().all(|b| b.is_ascii_alphanumeric())
}

/// The one term closest to `word_key` among those at least `min_length` long, with the same first
/// letter, the same digits and a length within two, whose distance `allowed` accepts. None when
/// two terms are equally close, since then there is no telling which was said. A term that goes on
/// where the word ends is another name, not another spelling; so is the other way round, but for
/// one letter too many ("redisk").
fn closest<'t, 'a>(
    word_key: &str,
    terms: &'t KnownTerms<'a>,
    min_length: usize,
    allowed: impl Fn(&Term, usize, usize) -> bool,
) -> Option<&'t Term<'a>> {
    let digits = |key: &str| key.bytes().filter(u8::is_ascii_digit).collect::<Vec<_>>();
    let word_digits = digits(word_key);
    let mut best: Option<(&Term<'a>, usize)> = None;
    let mut tied = false;
    for (term_key, term) in terms.iter() {
        if term_key.len() < min_length
            || term_key.as_bytes().first() != word_key.as_bytes().first()
            || term_key.len().abs_diff(word_key.len()) > 2
            || (term_key != word_key && term_key.starts_with(word_key))
            || (word_key.starts_with(term_key) && word_key.len() > term_key.len() + 1)
            || digits(term_key) != word_digits
        {
            continue;
        }
        let distance = edit_distance(term_key.as_bytes(), word_key.as_bytes());
        if !allowed(term, distance, term_key.len().max(word_key.len())) {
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
