//! Telling a translation from an answer that needs no Chinese: "百分之二十五" is "25%", and
//! "克劳德扣的" was "Claude Code" all along.

use std::borrow::Cow;
use std::collections::HashSet;

use super::units::{located_units, spoken_units};

/// Written after a number in place of the Chinese measure. Those in capitals (GB, °C) pass anyway.
const MEASURES: &[&str] = &[
    "kg", "g", "mg", "km", "m", "cm", "mm", "ml", "l", "h", "min", "s", "ms", "am", "pm", "px", "pt", "fps", "kwh", "x",
];

/// Whether `corrected`, in which none of the Chinese of `original` is left, puts it in another
/// language: it has a word that was not said and is neither a measure nor written as a name.
pub(super) fn is_translated(original: &str, corrected: &str) -> bool {
    let said: HashSet<Cow<str>> = spoken_units(original).into_iter().collect();
    located_units(corrected).iter().filter(|unit| !said.contains(&unit.text)).any(|unit| {
        let written = &corrected[unit.range.clone()];
        let is_name = written.is_ascii() && written.bytes().any(|b| b.is_ascii_uppercase());
        !is_name && !MEASURES.contains(&unit.text.as_ref())
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn numbers_names_and_words_that_were_said_need_no_chinese() {
        for (said, written) in [
            ("百分之二十五", "25%"),
            ("八十二点三公斤", "82.3 kg"),
            ("克劳德扣的", "Claude Code"),
            ("呃 git push origin main", "git push origin main"),
        ] {
            assert!(!is_translated(said, written), "{said} -> {written}");
        }
    }

    #[test]
    fn a_sentence_in_other_words_is_a_translation() {
        for (said, written) in [
            ("明天下午开会", "Meeting tomorrow afternoon."),
            ("我用 Python 写", "I write it in Python."),
            ("八十二点三公斤", "Eighty-two point three kilograms"),
            ("東京に行きます", "とうきょうにいきます"),
        ] {
            assert!(is_translated(said, written), "{said} -> {written}");
        }
    }
}
