//! What the Dictate check counts: units of meaning, the same in Chinese, Japanese, Korean and
//! Latin-script text.

use std::borrow::Cow;

/// Comparable units of meaning: each CJK character and each word in another script, lowercased.
/// Digits, list markers and punctuation are left out, so formatting a list does not count as
/// adding. Borrows from `text` except for words that needed lowercasing.
pub(super) fn spoken_units(text: &str) -> Vec<Cow<'_, str>> {
    let mut units = Vec::new();
    let mut word_start = None;
    for (index, c) in text.char_indices() {
        let is_cjk = is_cjk_unit(c);
        if !is_cjk && (c.is_alphabetic() || c == '\'') {
            word_start.get_or_insert(index);
            continue;
        }
        if let Some(start) = word_start.take() {
            units.push(lowercased(&text[start..index]));
        }
        if is_cjk {
            units.push(Cow::Borrowed(&text[index..index + c.len_utf8()]));
        }
    }
    if let Some(start) = word_start {
        units.push(lowercased(&text[start..]));
    }
    units
}

/// Whether `text` has Chinese characters (CJK Unified Ideographs).
pub(super) fn contains_han(text: &str) -> bool {
    text.chars().any(|c| matches!(c, '\u{4E00}'..='\u{9FFF}'))
}

/// A character that is a unit of its own: Han, kana, or a Hangul syllable.
fn is_cjk_unit(c: char) -> bool {
    matches!(c, '\u{4E00}'..='\u{9FFF}' | '\u{3040}'..='\u{30FF}' | '\u{AC00}'..='\u{D7AF}')
}

fn lowercased(word: &str) -> Cow<'_, str> {
    if word.chars().any(char::is_uppercase) { Cow::Owned(word.to_lowercase()) } else { Cow::Borrowed(word) }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn spoken_units_ignore_digits_punctuation_and_case() {
        assert_eq!(spoken_units("1. 牛奶\n2. Redis, redis!"), ["牛", "奶", "redis", "redis"]);
        assert_eq!(spoken_units("don't stop"), ["don't", "stop"]);
    }

    #[test]
    fn spoken_units_split_cjk_from_latin_words() {
        assert_eq!(spoken_units("我想用Python解析"), ["我", "想", "用", "python", "解", "析"]);
        assert_eq!(spoken_units("カタカナ한국"), ["カ", "タ", "カ", "ナ", "한", "국"]);
    }
}
