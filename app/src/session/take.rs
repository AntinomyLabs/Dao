//! One recording and what was read when it began: all that is needed to turn it into text, and
//! to do so again after a failure or an undone cancel.

use std::sync::OnceLock;

use platform::focus::FocusTarget;
use platform::insert;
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
    at_end: OnceLock<Option<FocusTarget>>,
}

impl Take {
    pub(super) fn new(recorded: Recorded, capture: Capture) -> Self {
        let Recorded { audio, has_gap } = recorded;
        let id = uuid::Uuid::new_v4().to_string();
        Self { id, at: now_millis(), audio, has_gap, capture, is_typed: true, at_end: OnceLock::new() }
    }

    /// Where the user was when they finished speaking; they may go on elsewhere meanwhile. Noted
    /// the first time this is called, so call it right then: brought back later, by Undo or Retry,
    /// the recording still belongs there.
    pub(super) fn at_end(&self) -> Option<&FocusTarget> {
        self.at_end.get_or_init(|| insert::settled_focus().filter(|target| !target.is_own_app())).as_ref()
    }

    /// Its text is going to be typed, and would go over whatever is selected then.
    pub(super) fn will_be_typed(&self) -> bool {
        self.is_typed && !self.is_rewrite()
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
        let (id, at) = (item.id.clone(), item.at);
        Self { id, at, audio, has_gap: false, capture, is_typed: false, at_end: OnceLock::new() }
    }
}

fn now_millis() -> u64 {
    use std::time::{SystemTime, UNIX_EPOCH};
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |since| since.as_millis() as u64)
}
