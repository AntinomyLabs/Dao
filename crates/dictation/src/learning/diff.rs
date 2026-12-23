//! Which parts of a dictation the user replaced, compared word by word (each CJK character and
//! punctuation mark on its own) along their longest common subsequence.

use crate::text::differences;

/// A part of the dictation the user replaced with something else.
pub(super) struct Hunk {
    pub heard: String,
    pub written: String,
    /// Nothing but spaces follows it in the dictation.
    pub at_end: bool,
}

/// The longest texts compared, in tokens; the table grows with the product of the two.
const MOST_TOKENS: usize = 600;
/// From this many words on, changing more than half of them is a rewrite, not corrections.
const REWRITE_FROM: usize = 6;

/// The replaced parts, in order; additions and deletions alone are left out. `None` for texts
/// too long to compare, or rewritten rather than corrected.
pub(super) fn replacements(dictated: &str, edited: &str) -> Option<Vec<Hunk>> {
    let (a, b) = (tokens(dictated), tokens(edited));
    if a.len() > MOST_TOKENS || b.len() > MOST_TOKENS {
        return None;
    }

    let mut hunks = Vec::new();
    let mut changed = 0;
    for (from, to) in differences(&a, &b) {
        changed += words(&a[from.clone()]);
        let (heard, written) = (a[from.clone()].concat(), b[to].concat());
        let (heard, written) = (heard.trim(), written.trim());
        if !heard.is_empty() && !written.is_empty() {
            let at_end = a[from.end..].iter().all(|token| token.trim().is_empty());
            hunks.push(Hunk { heard: heard.to_owned(), written: written.to_owned(), at_end });
        }
    }
    let total = words(&a);
    (total < REWRITE_FROM || changed * 2 <= total).then_some(hunks)
}

/// Tokens that are not spaces.
fn words(tokens: &[&str]) -> usize {
    tokens.iter().filter(|token| !token.trim().is_empty()).count()
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Kind {
    /// Latin letters and digits, with `+` and `#` (C++, C#).
    Word,
    Space,
    /// Anything else stands alone: a CJK character, a punctuation mark.
    Single,
}

fn kind(c: char) -> Kind {
    if c.is_ascii_alphanumeric() || c == '+' || c == '#' {
        Kind::Word
    } else if c.is_whitespace() {
        Kind::Space
    } else {
        Kind::Single
    }
}

fn tokens(text: &str) -> Vec<&str> {
    let mut tokens = Vec::new();
    let mut chars = text.char_indices().peekable();
    while let Some((start, c)) = chars.next() {
        let kind = kind(c);
        let mut end = start + c.len_utf8();
        while kind != Kind::Single
            && let Some(&(next, d)) = chars.peek()
            && self::kind(d) == kind
        {
            end = next + d.len_utf8();
            chars.next();
        }
        tokens.push(&text[start..end]);
    }
    tokens
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn words_spaces_and_characters_are_tokens() {
        assert_eq!(tokens("用 C++ 写,好"), ["用", " ", "C++", " ", "写", ",", "好"]);
    }

    #[test]
    fn replaced_parts_come_out_trimmed_and_in_order() {
        let hunks = replacements("a polerceco b red is c", "a PostgreSQL b Redis c").unwrap();
        let pairs: Vec<(&str, &str)> = hunks.iter().map(|h| (h.heard.as_str(), h.written.as_str())).collect();
        assert_eq!(pairs, [("polerceco", "PostgreSQL"), ("red is", "Redis")]);
        assert!(!hunks[1].at_end);
        assert!(replacements("one two three four five six", "uno dos tres cuatro five six").is_none());
        assert_eq!(replacements("hello", "hello world").unwrap().len(), 0, "an addition alone");
    }
}
