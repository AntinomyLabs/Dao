//! Keeps links, email addresses and secret-like words out of text that may leave this computer.

use std::sync::LazyLock;

use regex::{NoExpand, Regex};

use crate::text::{contains_ignoring_ascii_case, starts_with_ignoring_ascii_case};

/// What private text is replaced with.
const REDACTED: &str = "[redacted]";

/// Links and email addresses.
pub(super) static PRIVATE_TEXT: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"https?://\S+|www\.\S+|\S+@\S+").expect("valid pattern"));

static WORD: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\S+").expect("valid pattern"));

/// Replaces links, email addresses and secret-like words with `[redacted]`, before text from
/// the screen is sent anywhere.
pub fn redact_private_text(text: &str) -> String {
    let scrubbed = PRIVATE_TEXT.replace_all(text, NoExpand(REDACTED));
    let mut redacted = String::with_capacity(scrubbed.len());
    let mut copied = 0;
    for word in WORD.find_iter(&scrubbed) {
        let core = word.as_str().trim_matches(is_edge_punctuation);
        if core != REDACTED && looks_private(core) {
            redacted.push_str(&scrubbed[copied..word.start()]);
            redacted.push_str(REDACTED);
            copied = word.end();
        }
    }
    redacted.push_str(&scrubbed[copied..]);
    redacted
}

/// Whether a word looks like an API key, a token or a password.
pub(super) fn looks_private(word: &str) -> bool {
    const KEY_PREFIXES: [&str; 3] = ["sk-", "ghp_", "xoxb-"];
    const SECRET_WORDS: [&str; 4] = ["password", "secret", "api_key", "token"];
    KEY_PREFIXES.iter().any(|prefix| starts_with_ignoring_ascii_case(word, prefix))
        || SECRET_WORDS.iter().any(|secret| contains_ignoring_ascii_case(word, secret))
        || (word.len() >= 24 && word.bytes().all(|b| b.is_ascii_hexdigit()))
        || (word.len() >= 32 && word.bytes().all(|b| b.is_ascii_alphanumeric() || matches!(b, b'+' | b'/' | b'=')))
}

/// Punctuation trimmed from a word's ends before it is judged: marks such as `(`, `,` or `。`,
/// but not the `-_/+=` that keys contain.
fn is_edge_punctuation(c: char) -> bool {
    if c.is_ascii() {
        c.is_ascii_punctuation() && !matches!(c, '-' | '_' | '/' | '+' | '=')
    } else {
        !c.is_alphanumeric() && !c.is_whitespace()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keys_hashes_and_secret_words_look_private() {
        let keys = ["sk-abc123", "GHP_x", "xoxb-1", "myPassword", "API_KEY=1"];
        let encoded = ["dbf5d503dbf5d503dbf5d503", "QUJDREVGR0hJSktMTU5PUFFSU1RVVldYWVo="];
        for word in keys.into_iter().chain(encoded) {
            assert!(looks_private(word), "{word}");
        }
        for word in ["SwiftUI", "dbf5d503", "Kubernetes", "2026-07-05"] {
            assert!(!looks_private(word), "{word}");
        }
    }

    #[test]
    fn long_chinese_text_is_not_mistaken_for_a_key() {
        let sentence = "我们明天下午四点在三楼会议室开会讨论预算和人员安排然后再决定下一步怎么做";
        assert!(sentence.chars().count() >= 32);
        assert_eq!(redact_private_text(sentence), sentence);
    }

    #[test]
    fn punctuation_around_a_key_does_not_hide_it() {
        assert_eq!(redact_private_text("密钥是 “sk-abc123”。"), "密钥是 [redacted]");
        assert_eq!(redact_private_text("use \"ghp_abc\", then"), "use [redacted] then");
    }
}
