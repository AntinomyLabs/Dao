//! Words worth knowing from the screen: technical terms ("SwiftUI", "GPT-5.5", "K8s") for
//! recognition hints and spelling fixes, and capitalized names ("Redis") from the front window.
//! Only these words leave this module; links, email addresses and secret-like words never do.

mod codes;
mod private;

pub use private::redact_private_text;

use std::cmp::Reverse;
use std::collections::{HashMap, HashSet};
use std::sync::LazyLock;

use codes::looks_like_a_code;
use regex::Regex;

/// Terms taken from the focused field.
pub const FOCUSED_TERM_LIMIT: usize = 30;

/// Terms taken from the front window, unless the caller asks for another number.
pub const WINDOW_TERM_LIMIT: usize = 200;

/// Letters and digits, joined by `.`, `_`, `-` or `/` as in "Node.js" or "gpt-5.5".
static TOKEN: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"[A-Za-z0-9]+(?:[._/-][A-Za-z0-9]+)*").expect("valid pattern"));

/// Common words that look like terms in user interfaces.
const STOPWORDS: &[&str] = &["the", "and", "click", "button", "window", "settings", "today", "message", "user"];

/// Terms kept although they look like ordinary words.
const KNOWN_TERMS: &[&str] = &[
    "python",
    "typescript",
    "javascript",
    "openrouter",
    "moonshot",
    "kimi",
    "json",
    "api",
    "sdk",
    "cli",
    "sql",
    "web3",
    "sui",
    "swiftui",
    "appkit",
    "axobserver",
    "sfspeechrecognitionrequest",
    "contextualstrings",
    "openai-compatible",
    "gpt-5.5",
    "glm-5.2",
    "claude",
    "cursor",
    "ide",
];

/// Technical terms in the focused field's text, in order of appearance.
pub fn focused_terms(snippets: &[String]) -> Vec<String> {
    technical_terms(&without_private_text(snippets), FOCUSED_TERM_LIMIT)
}

/// Taken out before the text is split into words: half a key is no longer known as one.
fn without_private_text(texts: &[String]) -> Vec<String> {
    texts.iter().map(|text| redact_private_text(text)).collect()
}

/// Words in the front window's text: technical terms first, then capitalized names such as
/// "Redis" or "Vercel", the most frequent first. They only serve as spelling targets after
/// recognition, where ordinary English words are never rewritten, so a few sentence-initial words
/// in the list are harmless.
pub fn window_terms(texts: &[String], limit: usize) -> Vec<String> {
    let texts = &without_private_text(texts);
    let mut terms = technical_terms(texts, limit);
    let mut seen: HashSet<String> = terms.iter().map(|term| term.to_ascii_lowercase()).collect();
    let mut counts: HashMap<&str, usize> = HashMap::new();
    let mut names: Vec<&str> = Vec::new();
    for token in texts.iter().flat_map(|text| tokens(text)) {
        if let Some(count) = counts.get_mut(token) {
            *count += 1;
        } else if is_name(token) && !seen.contains(&token.to_ascii_lowercase()) {
            counts.insert(token, 1);
            names.push(token);
        }
    }
    // A stable sort, so equally frequent names stay in order of appearance.
    names.sort_by_key(|name| Reverse(counts[name]));
    for name in names {
        if terms.len() == limit {
            break;
        }
        if seen.insert(name.to_ascii_lowercase()) {
            terms.push(name.to_owned());
        }
    }
    terms
}

fn technical_terms(texts: &[String], limit: usize) -> Vec<String> {
    let mut seen = HashSet::new();
    let mut terms = Vec::new();
    for token in texts.iter().flat_map(|text| tokens(text)).filter(|token| is_technical(token)) {
        if terms.len() == limit {
            break;
        }
        if seen.insert(token.to_ascii_lowercase()) {
            terms.push(token.to_owned());
        }
    }
    terms
}

/// All ASCII, and none that looks like a password or a code.
fn tokens(text: &str) -> impl Iterator<Item = &str> {
    TOKEN.find_iter(text).map(|token| token.as_str()).filter(|token| !looks_like_a_code(token))
}

/// Spelled like code or a product: all caps, letters with digits or separators, or camelCase.
fn is_technical(token: &str) -> bool {
    if !(2..=64).contains(&token.len()) || is_stopword(token) {
        return false;
    }
    let has_letter = token.bytes().any(|b| b.is_ascii_alphabetic());
    KNOWN_TERMS.iter().any(|term| term.eq_ignore_ascii_case(token))
        || is_all_caps(token)
        || (has_letter && token.bytes().any(|b| b.is_ascii_digit()))
        || (has_letter && token.bytes().any(|b| matches!(b, b'.' | b'_' | b'-' | b'/')))
        || is_camel_case(token)
}

/// A capitalized word of reasonable length, as names are written.
fn is_name(token: &str) -> bool {
    (4..=24).contains(&token.len())
        && token.starts_with(|c: char| c.is_ascii_uppercase())
        && token.bytes().any(|b| b.is_ascii_lowercase())
        && !is_stopword(token)
}

fn is_stopword(token: &str) -> bool {
    STOPWORDS.iter().any(|stopword| stopword.eq_ignore_ascii_case(token))
}

/// "SQL", "HTTP": two to twelve letters, all uppercase.
fn is_all_caps(token: &str) -> bool {
    let letters = token.bytes().filter(u8::is_ascii_alphabetic).count();
    (2..=12).contains(&letters) && !token.bytes().any(|b| b.is_ascii_lowercase())
}

/// "useEffect", "AppKit": a lowercase letter followed by an uppercase one.
fn is_camel_case(token: &str) -> bool {
    token.as_bytes().windows(2).any(|pair| pair[0].is_ascii_lowercase() && pair[1].is_ascii_uppercase())
}
