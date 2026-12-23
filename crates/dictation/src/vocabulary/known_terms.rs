//! The terms the spelling pass knows, each under the key words are compared by.

use std::collections::HashMap;

pub(super) struct Term<'a> {
    /// The spelling to write.
    pub canonical: &'a str,
    /// From the user's dictionary: its casing is applied even to ordinary English words.
    pub is_user_term: bool,
}

pub(super) struct KnownTerms<'a> {
    by_key: HashMap<String, Term<'a>>,
}

impl<'a> KnownTerms<'a> {
    /// User terms first, so their spelling wins when the screen shows another casing. Only
    /// Latin-script terms: CJK homophones would need pinyin matching.
    pub fn new(user_terms: &[&'a str], terms: &[&'a str]) -> Self {
        let mut by_key = HashMap::new();
        let user = user_terms.iter().map(|term| (*term, true));
        let other = terms.iter().map(|term| (*term, false));
        for (raw, is_user_term) in user.chain(other) {
            let canonical = raw.trim();
            if !canonical.is_ascii() {
                continue;
            }
            let key = key(canonical);
            if key.len() >= 2 {
                by_key.entry(key).or_insert(Term { canonical, is_user_term });
            }
        }
        Self { by_key }
    }

    pub fn is_empty(&self) -> bool {
        self.by_key.is_empty()
    }

    /// The term whose key is exactly `key`.
    pub fn exact(&self, key: &str) -> Option<&Term<'a>> {
        self.by_key.get(key)
    }

    /// Every term with its key, in no particular order.
    pub fn iter(&self) -> impl Iterator<Item = (&str, &Term<'a>)> {
        self.by_key.iter().map(|(key, term)| (key.as_str(), term))
    }
}

/// How words and terms are compared: lowercase ASCII letters and digits, plus `+` and `#`
/// (C++, C#). "Node.js" and "nodejs" share a key.
pub(super) fn key(value: &str) -> String {
    value
        .bytes()
        .filter(|b| b.is_ascii_alphanumeric() || matches!(b, b'+' | b'#'))
        .map(|b| char::from(b.to_ascii_lowercase()))
        .collect()
}

/// Names made of two ordinary words, which recognizers write apart although nobody means the two
/// words. "One drive" and "linked in" are left out, since people do say those.
const SPLIT_NAMES: &[&str] = &[
    "bitbucket",
    "chatgpt",
    "clickhouse",
    "cloudflare",
    "deepmind",
    "deepseek",
    "dropbox",
    "fastapi",
    "github",
    "gitlab",
    "homebrew",
    "javascript",
    "langchain",
    "macbook",
    "mongodb",
    "openai",
    "openrouter",
    "powerpoint",
    "swiftui",
    "tensorflow",
    "typescript",
    "webassembly",
    "websocket",
    "whatsapp",
    "wordpress",
    "youtube",
];

pub(super) fn is_split_name(key: &str) -> bool {
    SPLIT_NAMES.contains(&key)
}

/// Casing an ordinary word would not have, as in "TypeScript", "GitHub", "SQL" or "iOS".
pub(super) fn has_distinctive_casing(value: &str) -> bool {
    let mut letters = value.chars().filter(char::is_ascii_alphabetic).peekable();
    let starts_uppercase = letters.peek().is_some_and(char::is_ascii_uppercase);
    let uppercase = letters.filter(char::is_ascii_uppercase).count();
    uppercase >= 2 || (uppercase == 1 && !starts_uppercase)
}

/// Letters, and all of them capitals: an abbreviation ("SQL"), or a heading or button ("ERROR").
pub(super) fn is_all_caps(value: &str) -> bool {
    value.bytes().any(|b| b.is_ascii_uppercase()) && !value.bytes().any(|b| b.is_ascii_lowercase())
}
