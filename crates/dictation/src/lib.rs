//! Pure dictation logic: the context read from the screen, prompts, checks on the language
//! model's output, and spelling fixes. No I/O, no threads, so everything here is unit-tested.
//!
//! One dictation uses it in this order:
//! 1. At the start: [`terms::focused_terms`] from the focused field, [`AppCategory::from_app_id`],
//!    [`CursorText`], [`vocabulary_hints`] into a [`FocusContext`], and [`recognition_hints`]
//!    for the recognizer. [`terms::window_terms`] and [`WindowText`] once the window is read.
//! 2. After recognition: [`vocabulary::replace_heard`] writes the words the user taught it, then
//!    [`vocabulary::correct`] fixes spellings of known words.
//! 3. With a language model: [`check::should_skip_model`], [`prompt::system_prompt`], then
//!    [`check::normalize_model_output`] and [`check::rejection_reason`] on what comes back.
//! 4. After insertion: [`learning`] finds the words the user corrected by hand.
//!
//! A rewrite of the selected text goes the same way up to step 2; then [`prompt::rewrite_prompt`],
//! [`prompt::rewrite_message`] and [`check::rewritten`].

mod app_category;
mod context;
mod hints;
mod language;
mod text;

pub mod check;
pub mod learning;
pub mod prompt;
pub mod terms;
pub mod vocabulary;

pub use app_category::AppCategory;
pub use context::{CursorText, FocusContext, WindowText};
pub use hints::{RECOGNITION_HINT_LIMIT, VOCABULARY_HINT_LIMIT, recognition_hints, vocabulary_hints};
pub use language::Language;
