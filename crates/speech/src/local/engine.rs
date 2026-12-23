use std::path::Path;
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread::{self, Thread};
use std::time::Duration;

use dictation::Language;
use transcribe_cpp::{CancelToken, Error, Model, RunOptions, Session, Transcript};

use super::join::join;
use super::pieces::pieces;
use super::{made_up, moss};
use crate::{Audio, RecognitionError, RecognitionRequest, Recognizer};

/// How many hint words are passed to models that take a vocabulary.
const VOCABULARY_LIMIT: usize = 50;
/// SenseVoice gets less accurate past the length it was trained on.
const SENSEVOICE_SECONDS: usize = 30;
/// A session keeps the memory its longest recording took. After one longer than this, a new one
/// takes its place.
const LONG_SECONDS: f32 = 60.0;
/// How often to look whether the text is still wanted.
const LOOK_EVERY: Duration = Duration::from_millis(50);

/// Lets the system have the graphics memory back while nobody speaks. Without this the engine
/// wakes up 200 times a second for as long as the app runs, to keep a model of over a gigabyte
/// from being moved out of memory. With it, a dictation after a pause takes a tenth of a second
/// longer.
///
/// # Safety
/// The engine reads this from the environment, which may only be changed while there is a single
/// thread: call it first thing in `main`.
pub unsafe fn rest_when_idle() {
    // SAFETY: the caller promises that no other thread is there to read the environment.
    unsafe { std::env::set_var("GGML_METAL_NO_RESIDENCY", "1") };
}

/// Recognition on this computer. Loading a model takes a moment, so the app creates this once
/// (in the background, at launch) and keeps it while the model setting stays the same.
pub struct LocalRecognizer {
    session: Mutex<Session>,
    takes_vocabulary: bool,
    /// The languages it can be told to expect, as two-letter codes. Empty if it does not say.
    languages: Vec<String>,
    is_moss: bool,
    /// How many seconds it takes at once, if not everything.
    takes_seconds: Option<usize>,
    /// Whether it says something even when there was nothing to hear.
    makes_things_up: bool,
}

impl LocalRecognizer {
    pub fn load(path: &Path) -> Result<Self, RecognitionError> {
        if !runs_on_this_processor() {
            let why = "this computer's processor is too old for on-device models (it has no AVX2)";
            return Err(RecognitionError::Engine(why.into()));
        }
        let model = Model::load(path).map_err(engine_error)?;
        let takes_vocabulary = model.supports(transcribe_cpp::Feature::Vocabulary);
        let languages = model.capabilities().map_err(engine_error)?.languages;
        let arch = model.arch();
        let session = model.session().map_err(engine_error)?;
        Ok(Self {
            session: Mutex::new(session),
            takes_vocabulary,
            languages,
            is_moss: arch == "moss",
            takes_seconds: (arch == "sensevoice").then_some(SENSEVOICE_SECONDS),
            makes_things_up: matches!(arch.as_str(), "moss" | "qwen3_asr"),
        })
    }
}

impl Recognizer for LocalRecognizer {
    fn recognize(&self, audio: &Audio, request: &RecognitionRequest<'_>) -> Result<String, RecognitionError> {
        if self.makes_things_up && !request.insists && !made_up::has_speech(audio.samples()) {
            log::info!("nothing in the recording stands out as speech");
            return Ok(String::new());
        }
        let options = RunOptions {
            language: language_hint(&self.languages, request.language),
            vocabulary: if self.takes_vocabulary {
                request.hints.iter().take(VOCABULARY_LIMIT).cloned().collect()
            } else {
                Vec::new()
            },
            ..RunOptions::default()
        };
        // One dictation at a time; a poisoned lock only means an earlier run panicked.
        let mut session = self.session.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
        // Some models cannot be stopped once they run, so one cancelled while it waited never starts.
        if !(request.is_wanted)() {
            return Ok(String::new());
        }
        let token = CancelToken::new();
        session.set_cancel_token(&token);
        let run = |session: &mut Session, samples: &[f32]| {
            let transcript = session.run(samples, &options).or_else(what_it_wrote)?;
            Ok(if self.is_moss { moss::plain_text(&transcript.raw_text) } else { transcript.text.trim().to_owned() })
        };
        let text: Result<String, RecognitionError> =
            cancel_when(&|| !(request.is_wanted)(), &token, || match self.takes_seconds {
                None => run(&mut session, audio.samples()),
                Some(seconds) => {
                    let texts = pieces(audio.samples(), seconds).into_iter().map(|piece| run(&mut session, piece));
                    texts.collect::<Result<Vec<_>, _>>().map(join)
                }
            });
        if audio.seconds() > LONG_SECONDS
            && let Ok(fresh) = session.model().session()
        {
            *session = fresh;
        }
        let text = text?;
        if self.makes_things_up && made_up::is_hints_read_out(&text, &options.vocabulary, audio.samples()) {
            log::info!("the model only read out the hints");
            return Ok(String::new());
        }
        Ok(text)
    }
}

/// Does `work`, and cancels `token` as soon as `is_over` says so: a cancelled dictation must not
/// keep the next one waiting for the engine.
fn cancel_when<R>(is_over: &(dyn Fn() -> bool + Sync), token: &CancelToken, work: impl FnOnce() -> R) -> R {
    /// Lets the one who looks go at once, also when the work panics.
    struct Done<'a>(&'a AtomicBool, Thread);
    impl Drop for Done<'_> {
        fn drop(&mut self) {
            self.0.store(true, Ordering::Release);
            self.1.unpark();
        }
    }
    let done = AtomicBool::new(false);
    thread::scope(|scope| {
        let watcher = scope.spawn(|| {
            while !done.load(Ordering::Acquire) {
                if is_over() {
                    token.cancel();
                    return;
                }
                thread::park_timeout(LOOK_EVERY);
            }
        });
        let _done = Done(&done, watcher.thread().clone());
        work()
    })
}

/// What the model wrote before it was stopped for going round in circles or on without an end.
/// Most of a long dictation is better than none of it.
fn what_it_wrote(error: Error) -> Result<Transcript, RecognitionError> {
    match error {
        Error::OutputTruncated { partial: Some(partial), .. }
        | Error::OutputRepetition { partial: Some(partial), .. }
            if !partial.text.trim().is_empty() =>
        {
            log::warn!("the model stopped before the end; what it wrote until then is used");
            Ok(*partial)
        }
        error => Err(engine_error(error)),
    }
}

/// The engine refuses a language the model does not list (MOSS lists only Chinese and English), so
/// such a model is left to find out by itself.
fn language_hint(listed: &[String], language: Language) -> Option<String> {
    let code = language.iso639();
    (listed.is_empty() || listed.iter().any(|listed| listed == code)).then(|| code.to_owned())
}

/// The engine is built for these (`.cargo/config.toml`), and ends the whole app where one is missing.
#[cfg(all(target_arch = "x86_64", not(target_os = "macos")))]
fn runs_on_this_processor() -> bool {
    is_x86_feature_detected!("avx2")
        && is_x86_feature_detected!("fma")
        && is_x86_feature_detected!("f16c")
        && is_x86_feature_detected!("bmi2")
}

/// The engine is built for the oldest processor there is of the kind.
#[cfg(not(all(target_arch = "x86_64", not(target_os = "macos"))))]
fn runs_on_this_processor() -> bool {
    true
}

fn engine_error(error: transcribe_cpp::Error) -> RecognitionError {
    RecognitionError::Engine(error.to_string())
}

#[cfg(test)]
mod tests {
    use std::time::Instant;

    use super::*;

    #[test]
    fn only_languages_the_model_lists_are_named() {
        let listed = ["en".to_owned(), "zh".to_owned()];
        assert_eq!(language_hint(&listed, Language::TraditionalChinese).as_deref(), Some("zh"));
        assert_eq!(language_hint(&listed, Language::Japanese), None);
        assert_eq!(language_hint(&[], Language::Japanese).as_deref(), Some("ja"));
    }

    #[test]
    fn work_that_is_done_waits_for_nobody() {
        let started = Instant::now();
        assert_eq!(cancel_when(&|| false, &CancelToken::new(), || 7), 7);
        assert!(started.elapsed() < LOOK_EVERY);
    }

    #[test]
    fn nobody_waits_for_work_that_panicked() {
        let work = || cancel_when(&|| false, &CancelToken::new(), || panic!("on purpose"));
        assert!(std::panic::catch_unwind(std::panic::AssertUnwindSafe(work)).is_err());
    }

    #[test]
    fn what_was_written_before_the_model_was_stopped_is_kept() {
        let partial = |text: &str| Some(Box::new(Transcript { text: text.into(), ..Transcript::default() }));
        let looped = Error::OutputRepetition { message: String::new(), partial: partial("第一件事是") };
        assert_eq!(what_it_wrote(looped).unwrap().text, "第一件事是");
        let empty = Error::OutputTruncated { message: String::new(), partial: partial(" ") };
        assert!(what_it_wrote(empty).is_err());
        assert!(what_it_wrote(Error::Backend("no".into())).is_err());
    }
}
