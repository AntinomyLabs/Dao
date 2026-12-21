//! Pure dictation logic: the context read from the screen, prompts, checks on the language
//! model's output, and spelling fixes. No I/O, no threads, so everything here is unit-tested.

mod language;

pub use language::Language;
