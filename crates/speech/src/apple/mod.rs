//! The system's own speech recognizer on macOS 26 and later (SpeechAnalyzer): nothing to download
//! from us, and nothing leaves the computer. Elsewhere it is simply not available.

use dictation::Language;

use crate::{Audio, RecognitionError, RecognitionRequest, Recognizer};

#[cfg(target_os = "macos")]
mod bridge;

/// Whether this system has the recognizer: macOS 26 or later.
pub fn available() -> bool {
    #[cfg(target_os = "macos")]
    return bridge::available();
    #[cfg(not(target_os = "macos"))]
    false
}

/// Gets the recognizer ready for `language`: the system downloads its model for that language
/// if it has not yet (usually it has). Slow the first time; call it off the dictation path.
pub fn prepare(language: Language) -> Result<(), RecognitionError> {
    #[cfg(target_os = "macos")]
    return bridge::prepare(language);
    #[cfg(not(target_os = "macos"))]
    {
        let _ = language;
        Err(unavailable())
    }
}

/// Recognizes with the system's recognizer. Holds nothing: the system keeps its model loaded.
pub struct AppleRecognizer;

impl Recognizer for AppleRecognizer {
    fn recognize(&self, audio: &Audio, request: &RecognitionRequest<'_>) -> Result<String, RecognitionError> {
        #[cfg(target_os = "macos")]
        return bridge::transcribe(audio, request);
        #[cfg(not(target_os = "macos"))]
        {
            let _ = (audio, request);
            Err(unavailable())
        }
    }
}

#[cfg(not(target_os = "macos"))]
fn unavailable() -> RecognitionError {
    RecognitionError::Setup("Apple's recognizer is only on macOS".into())
}
