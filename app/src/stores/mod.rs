//! What the app keeps between launches besides the settings: history, dictionary, and words
//! to suggest for it.
//! Each is a small JSON file read once at launch and written whole on every change.

mod dictionary;
mod history;
mod recordings;
mod slow_apps;
mod suggestions;

pub use dictionary::{Dictionary, Term};
pub use history::{History, HistoryItem};
pub use slow_apps::SlowApps;
pub use suggestions::{Suggestion, Suggestions};
