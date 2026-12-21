//! CJK input methods can take a simulated Cmd+V into their composition instead of pasting.
//! For the paste, switch to a plain layout (ABC, else US) and switch back afterwards, unless
//! the user switched meanwhile. Ported from `InputSourceManager.swift`.

use dispatch2::run_on_main;

use super::tis::Source;

/// ABC is the modern default; US is kept for older or customized setups.
const PLAIN_LAYOUTS: [&str; 2] = ["com.apple.keylayout.ABC", "com.apple.keylayout.US"];

/// Words in the ids of Chinese, Japanese and Korean input methods, Apple's and others'.
const CJK_ID_WORDS: [&str; 8] = ["pinyin", "kotoeri", "hangul", "hiragana", "japanese", "korean", "chinese", "zhuyin"];

/// A switch to a plain layout made for one paste, if one was needed.
pub(in crate::insert) struct InputSwitch {
    /// (the user's input source, the plain layout we chose), by id.
    switched: Option<(String, String)>,
}

impl InputSwitch {
    pub(in crate::insert) fn to_plain() -> InputSwitch {
        let switched = run_on_main(|_| {
            let current = Source::current()?;
            let id = current.id();
            if !is_cjk(&id, &current.languages()) {
                return None;
            }
            let plain = PLAIN_LAYOUTS.iter().find_map(|id| Source::with_id(id))?;
            plain.select().then(|| (id, plain.id()))
        });
        InputSwitch { switched }
    }

    pub(in crate::insert) fn is_switched(&self) -> bool {
        self.switched.is_some()
    }

    pub(in crate::insert) fn restore(self) {
        let Some((original, plain)) = self.switched else {
            return;
        };
        run_on_main(move |_| {
            if Source::current().is_some_and(|current| current.id() == plain)
                && let Some(original) = Source::with_id(&original)
            {
                original.select();
            }
        });
    }
}

fn is_cjk(id: &str, languages: &[String]) -> bool {
    let id = id.to_lowercase();
    let language_is_cjk = languages.iter().any(|language| {
        let primary = language.split(['-', '_']).next().unwrap_or_default().to_lowercase();
        matches!(primary.as_str(), "zh" | "ja" | "ko" | "yue")
    });
    language_is_cjk || CJK_ID_WORDS.iter().any(|word| id.contains(word))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn languages(list: &[&str]) -> Vec<String> {
        list.iter().map(|language| language.to_string()).collect()
    }

    #[test]
    fn apple_and_third_party_cjk_input_methods_are_recognized() {
        assert!(is_cjk("com.apple.inputmethod.SCIM.ITABC", &languages(&["zh-Hans"])));
        assert!(is_cjk("com.apple.inputmethod.Kotoeri.RomajiTyping.Japanese", &[]));
        assert!(is_cjk("com.apple.inputmethod.Korean.2SetKorean", &languages(&["ko"])));
        assert!(is_cjk("com.sogou.inputmethod.sogou.pinyin", &[]));
        assert!(is_cjk("im.rime.inputmethod.Squirrel.Hans", &languages(&["zh-Hans", "zh-Hant"])));
    }

    #[test]
    fn plain_layouts_are_not() {
        assert!(!is_cjk("com.apple.keylayout.ABC", &languages(&["en"])));
        assert!(!is_cjk("com.apple.keylayout.German", &languages(&["de"])));
        // "ko" inside a word is not Korean.
        assert!(!is_cjk("com.example.keylayout.Kodiak", &languages(&["en"])));
    }
}
