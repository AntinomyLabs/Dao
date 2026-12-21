use std::path::Path;
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread;
use std::time::Duration;

use transcribe_cpp::{CancelToken, Model, RunOptions, Session};

use crate::{Audio, RecognitionError, RecognitionRequest, Recognizer};

/// How many hint words are passed to models that take a vocabulary.
const VOCABULARY_LIMIT: usize = 50;
/// How often to look whether the text is still wanted.
const LOOK_EVERY: Duration = Duration::from_millis(50);

/// Recognition on this computer. Loading a model takes a moment, so the app creates this once
/// (in the background, at launch) and keeps it while the model setting stays the same.
pub struct LocalRecognizer {
    session: Mutex<Session>,
    takes_vocabulary: bool,
}

impl LocalRecognizer {
    pub fn load(path: &Path) -> Result<Self, RecognitionError> {
        let model = Model::load(path).map_err(engine_error)?;
        let takes_vocabulary = model.supports(transcribe_cpp::Feature::Vocabulary);
        let session = model.session().map_err(engine_error)?;
        Ok(Self { session: Mutex::new(session), takes_vocabulary })
    }
}

impl Recognizer for LocalRecognizer {
    fn recognize(&self, audio: &Audio, request: &RecognitionRequest<'_>) -> Result<String, RecognitionError> {
        let options = RunOptions {
            language: Some(request.language.iso639().to_owned()),
            vocabulary: if self.takes_vocabulary {
                request.hints.iter().take(VOCABULARY_LIMIT).cloned().collect()
            } else {
                Vec::new()
            },
            ..RunOptions::default()
        };
        // One dictation at a time; a poisoned lock only means an earlier run panicked.
        let mut session = self.session.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
        let token = CancelToken::new();
        session.set_cancel_token(&token);
        let done = AtomicBool::new(false);
        // A cancelled dictation must not keep the next one waiting for the engine.
        let transcript = thread::scope(|scope| {
            scope.spawn(|| {
                while !done.load(Ordering::Relaxed) {
                    if !(request.is_wanted)() {
                        token.cancel();
                        return;
                    }
                    thread::park_timeout(LOOK_EVERY);
                }
            });
            let transcript = session.run(audio.samples(), &options);
            done.store(true, Ordering::Relaxed);
            transcript
        });
        Ok(transcript.map_err(engine_error)?.text.trim().to_owned())
    }
}

fn engine_error(error: transcribe_cpp::Error) -> RecognitionError {
    RecognitionError::Engine(error.to_string())
}
