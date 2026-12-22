//! One recording and what was read when it began: all that is needed to turn it into text, and
//! to do so again after a failure or an undone cancel.

use speech::{Audio, Recorded};

use super::capture::Capture;
use crate::settings::Settings;
use crate::stores::HistoryItem;

pub struct Take {
    /// Its history item's id, so that a retry replaces the item that failed.
    pub id: String,
    /// When recording ended, Unix time in milliseconds.
    pub at: u64,
    pub audio: Audio,
    /// The microphone went away for a while in the middle.
    pub(super) has_gap: bool,
    pub(super) capture: Capture,
    /// False when retried from History: the text is shown there, not typed anywhere.
    pub(super) is_typed: bool,
}

impl Take {
    pub(super) fn new(recorded: Recorded, capture: Capture) -> Self {
        let Recorded { audio, has_gap } = recorded;
        Self { id: uuid::Uuid::new_v4().to_string(), at: now_millis(), audio, has_gap, capture, is_typed: true }
    }

    /// It says what to do with the text selected then.
    pub(super) fn is_rewrite(&self) -> bool {
        self.capture.subject.is_some()
    }

    /// The app dictated into.
    pub fn app_name(&self) -> Option<&str> {
        self.capture.context.app_name.as_deref()
    }

    /// A failed dictation from History, to be recognized again with today's settings. What was
    /// on screen then is gone, so only the dictionary helps.
    pub fn from_history(item: &HistoryItem, audio: Audio, settings: &Settings, dictionary: &[String]) -> Self {
        let capture = Capture::of_app(item.app.as_deref(), settings, dictionary);
        Self { id: item.id.clone(), at: item.at, audio, has_gap: false, capture, is_typed: false }
    }
}

fn now_millis() -> u64 {
    use std::time::{SystemTime, UNIX_EPOCH};
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |since| since.as_millis() as u64)
}
