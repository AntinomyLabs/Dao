//! The system's English dictionary, for the spelling pass: a recognized word that the
//! dictionary knows is left alone rather than "corrected" into a similar vocabulary term.
//!
//! macOS asks NSSpellChecker, Windows its spell checker (ISpellChecker), and Linux reads the
//! hunspell `en_US` dictionary when one is installed.

// Pure parsing, so it is also built for tests on every system.
#[cfg(any(target_os = "linux", test))]
mod hunspell;
#[cfg(target_os = "linux")]
mod linux;
#[cfg(target_os = "macos")]
mod macos;
#[cfg(target_os = "windows")]
mod windows;

#[cfg(target_os = "linux")]
use linux as sys;
#[cfg(target_os = "macos")]
use macos as sys;
#[cfg(target_os = "windows")]
use windows as sys;

/// `word` is a correctly spelled English word. `false` when no dictionary is available.
pub fn is_known_word(word: &str) -> bool {
    let word = word.trim();
    !word.is_empty() && sys::is_known_word(word)
}
