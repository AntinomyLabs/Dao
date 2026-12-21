//! macOS: NSSpellChecker, on the main thread like the rest of AppKit.

use dispatch2::run_on_main;
use objc2_app_kit::NSSpellChecker;
use objc2_foundation::{NSNotFound, NSString};

pub(super) fn is_known_word(word: &str) -> bool {
    let word = word.to_owned();
    run_on_main(move |_| {
        let checker = NSSpellChecker::sharedSpellChecker();
        let word = NSString::from_str(&word);
        let language = NSString::from_str("en");
        // SAFETY: valid strings; a null word count pointer is allowed.
        let misspelled = unsafe {
            checker.checkSpellingOfString_startingAt_language_wrap_inSpellDocumentWithTag_wordCount(
                &word,
                0,
                Some(&language),
                false,
                0,
                std::ptr::null_mut(),
            )
        };
        misspelled.location == NSNotFound as usize
    })
}
