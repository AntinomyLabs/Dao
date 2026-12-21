//! Windows: the system spell checker (ISpellChecker, Windows 8 and later), one per thread.

use windows::Win32::Globalization::{ISpellChecker, ISpellCheckerFactory, SpellCheckerFactory};
use windows::Win32::System::Com::{CLSCTX_INPROC_SERVER, CoCreateInstance};
use windows::core::{HSTRING, w};

use crate::com::ensure_mta;

pub(super) fn is_known_word(word: &str) -> bool {
    thread_local! {
        static CHECKER: Option<ISpellChecker> = english_checker();
    }
    CHECKER.with(|checker| {
        let Some(checker) = checker else {
            return false;
        };
        // SAFETY: a valid checker and string; the enumerator lists the spelling errors.
        let Ok(errors) = (unsafe { checker.Check(&HSTRING::from(word)) }) else {
            return false;
        };
        let mut first = None;
        // SAFETY: `first` is a valid place for the first error, if any.
        let _ = unsafe { errors.Next(&mut first) };
        first.is_none()
    })
}

fn english_checker() -> Option<ISpellChecker> {
    ensure_mta();
    // SAFETY: creating the system's in-process spell checker factory.
    let factory: ISpellCheckerFactory =
        unsafe { CoCreateInstance(&SpellCheckerFactory, None, CLSCTX_INPROC_SERVER) }.ok()?;
    let language = w!("en-US");
    // SAFETY: valid factory and language tag.
    let supported = unsafe { factory.IsSupported(language) }.ok()?;
    if !supported.as_bool() {
        return None;
    }
    // SAFETY: as above.
    unsafe { factory.CreateSpellChecker(language) }.ok()
}
