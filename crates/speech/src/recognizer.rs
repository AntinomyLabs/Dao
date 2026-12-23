use dictation::Language;

use crate::Audio;

/// What a recognizer may use besides the audio.
#[derive(Clone, Copy)]
pub struct RecognitionRequest<'a> {
    pub language: Language,
    /// Words likely to be said, most important first: the user's dictionary, then words on
    /// screen. Services take only so many; each takes from the front.
    pub hints: &'a [String],
    /// The app being dictated into, for services that accept a prompt.
    pub app_name: Option<&'a str>,
    /// The user asked for this recording again: it does hold something, whatever it sounds like.
    pub insists: bool,
    /// Whether anyone still waits for the text. A recognizer that keeps this computer busy, or
    /// others waiting, looks now and then and gives up.
    pub is_wanted: &'a (dyn Fn() -> bool + Sync),
}

/// Turns recorded speech into text. Each on-device engine and each online service is one
/// module that implements this. Calls block, so run them off the UI thread.
pub trait Recognizer: Send + Sync {
    fn recognize(&self, audio: &Audio, request: &RecognitionRequest<'_>) -> Result<String, RecognitionError>;
}

#[derive(Debug, thiserror::Error)]
pub enum RecognitionError {
    /// The user has to fix something: a missing or rejected key, no credit, an unknown model.
    #[error("{0}")]
    Setup(String),
    /// Worth trying again later: network trouble, a rate limit, a server error, a timeout.
    #[error("{0}")]
    Transient(String),
    /// The on-device engine failed or its model is not installed.
    #[error("{0}")]
    Engine(String),
}
