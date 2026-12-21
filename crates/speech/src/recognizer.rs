use dictation::Language;

use crate::Audio;

/// What a recognizer may use besides the audio.
#[derive(Clone, Copy, Debug)]
pub struct RecognitionRequest<'a> {
    pub language: Language,
    /// Words likely to be said, most important first: the user's dictionary, then words on
    /// screen. Services take only so many; each takes from the front.
    pub hints: &'a [String],
    /// The app being dictated into, for services that accept a prompt.
    pub app_name: Option<&'a str>,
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
