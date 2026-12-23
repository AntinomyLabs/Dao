//! What the Dictate check counts: units of meaning, the same in Chinese, Japanese, Korean and
//! Latin-script text.

use std::borrow::Cow;
use std::ops::Range;

use crate::text::straight_apostrophes;

/// A unit and where it stands in its text.
pub(super) struct Unit<'a> {
    /// Lowercased, with a straight apostrophe, so that "Don’t" is "don't".
    pub text: Cow<'a, str>,
    pub range: Range<usize>,
}

/// Comparable units of meaning: each CJK character and each word in another script, lowercased.
/// Digits, list markers and punctuation are left out, so formatting a list does not count as
/// adding. Borrows from `text` except for words that needed another form.
pub(super) fn spoken_units(text: &str) -> Vec<Cow<'_, str>> {
    located_units(text).into_iter().map(|unit| unit.text).collect()
}

/// The [`spoken_units`] with their places.
pub(super) fn located_units(text: &str) -> Vec<Unit<'_>> {
    let mut units = Vec::new();
    let mut word_start = None;
    for (index, c) in text.char_indices() {
        let is_cjk = is_cjk_unit(c);
        if !is_cjk && (c.is_alphabetic() || APOSTROPHES.contains(&c) || is_accent(c)) {
            word_start.get_or_insert(index);
            continue;
        }
        if let Some(start) = word_start.take() {
            units.extend(word(text, start..index));
        }
        if is_cjk {
            let range = index..index + c.len_utf8();
            units.push(Unit { text: Cow::Borrowed(&text[range.clone()]), range });
        }
    }
    if let Some(start) = word_start {
        units.extend(word(text, start..text.len()));
    }
    units
}

const APOSTROPHES: [char; 2] = ['\'', '’'];

/// An accent written after its letter, as in "é" from some keyboards, or in "i̇", which is what "İ"
/// is in lowercase.
fn is_accent(c: char) -> bool {
    matches!(c, '\u{0300}'..='\u{036F}')
}

/// The word at `range`, without the marks that quote it. None when it was nothing but marks.
fn word(text: &str, range: Range<usize>) -> Option<Unit<'_>> {
    let unquoted = text[range.clone()].trim_start_matches(APOSTROPHES);
    let start = range.end - unquoted.len();
    let word = unquoted.trim_end_matches(APOSTROPHES);
    let range = start..start + word.len();
    (!word.is_empty()).then(|| Unit { text: comparable(word), range })
}

/// Whether `text` has Chinese characters (CJK Unified Ideographs).
pub(super) fn contains_han(text: &str) -> bool {
    text.chars().any(|c| matches!(c, '\u{4E00}'..='\u{9FFF}'))
}

/// A character that is a unit of its own: Han, kana, or a Hangul syllable.
pub(super) fn is_cjk_unit(c: char) -> bool {
    matches!(c, '\u{4E00}'..='\u{9FFF}' | '\u{3040}'..='\u{30FF}' | '\u{AC00}'..='\u{D7AF}')
}

fn comparable(word: &str) -> Cow<'_, str> {
    if word.chars().any(|c| c.is_uppercase() || c == '’') {
        Cow::Owned(straight_apostrophes(word).to_lowercase())
    } else {
        Cow::Borrowed(word)
    }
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
    fn an_apostrophe_is_the_same_curly_or_straight_and_a_quote_is_none() {
        assert_eq!(spoken_units("Don’t say ‘yes’ or 'no' ’"), ["don't", "say", "yes", "or", "no"]);
        let ranges: Vec<_> = located_units("用 ‘Redis’").into_iter().map(|unit| unit.range).collect();
        assert_eq!(ranges, [0..3, 7..12]);
    }

    #[test]
    fn an_accent_belongs_to_its_letter() {
        assert_eq!(spoken_units("cafe\u{301} İzmir"), ["cafe\u{301}", "i\u{307}zmir"]);
        assert_eq!(spoken_units(&"İzmir".to_lowercase()), ["i\u{307}zmir"]);
    }

    #[test]
    fn spoken_units_split_cjk_from_latin_words() {
        assert_eq!(spoken_units("我想用Python解析"), ["我", "想", "用", "python", "解", "析"]);
        assert_eq!(spoken_units("カタカナ한국"), ["カ", "タ", "カ", "ナ", "한", "국"]);
    }
}
