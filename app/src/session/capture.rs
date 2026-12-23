//! What is read when recording starts. The focused field is read at once (a few
//! milliseconds); the whole front window is read on a thread of its own while the user
//! speaks, within its own time budget, and collected when recording stops.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, OnceLock, PoisonError};
use std::thread::{self, JoinHandle};

use cloud::transcription::{OpenAiTranscriber, OpenRouterTranscriber};
use dictation::{AppCategory, CursorText, FocusContext};
use platform::focus::{self, FocusTarget, WindowRead};
use platform::insert;

use super::rewrite::Subject;

use crate::settings::{AfterRecognition, RecognitionProvider, Settings};

pub(super) struct Capture {
    /// The field to insert into; `None` when nothing editable outside this app has focus.
    pub target: Option<FocusTarget>,
    /// The text to rewrite: what is said is about it. `None` for a dictation.
    pub subject: Option<Subject>,
    /// Words from the focused field: recognition hints and spellings to fix toward.
    pub focused_terms: Vec<String>,
    /// What the language model may see. Window text is added when recording stops.
    pub context: FocusContext,
    window: WindowReading,
}

/// The front window, being read on a thread of its own.
#[derive(Default)]
struct WindowReading {
    reader: Mutex<Option<JoinHandle<WindowRead>>>,
    read: OnceLock<Option<WindowRead>>,
    /// Set once the text is wanted, or nobody wants it any more: no more waiting for a slow app.
    wanted: Arc<AtomicBool>,
}

impl WindowReading {
    fn start(target: FocusTarget) -> Self {
        let wanted = Arc::new(AtomicBool::new(false));
        let is_wanted = Arc::clone(&wanted);
        let reader = thread::spawn(move || focus::read_window(&target, &|| !is_wanted.load(Ordering::Relaxed)));
        Self { reader: Mutex::new(Some(reader)), read: OnceLock::new(), wanted }
    }

    fn get(&self) -> Option<&WindowRead> {
        self.wanted.store(true, Ordering::Relaxed);
        let reader = || self.reader.lock().unwrap_or_else(PoisonError::into_inner).take();
        self.read.get_or_init(|| reader()?.join().ok()).as_ref()
    }
}

impl Drop for WindowReading {
    fn drop(&mut self) {
        self.wanted.store(true, Ordering::Relaxed);
    }
}

impl Capture {
    /// `dictionary`: the user's terms, which the language model hears about first.
    pub fn begin(settings: &Settings, dictionary: &[String], subject: Option<Subject>) -> Self {
        warm_connections(settings, settings.uses_language_model() || subject.is_some());
        // Our own windows are never a target: the capsule and settings are not where text goes.
        let target = insert::settled_focus().filter(|target| !target.is_own_app());
        // A rewrite is about the selection alone: no other text on screen goes along.
        let polishing = settings.uses_language_model() && subject.is_none();
        let dictating = polishing && settings.after_recognition == AfterRecognition::Dictate;

        let reads_window = settings.use_window_words || (polishing && settings.share_window_text);
        let window = target.clone().filter(|_| reads_window).map(WindowReading::start);

        let focused_terms = target
            .as_ref()
            .filter(|_| settings.use_window_words)
            .map(|target| dictation::terms::focused_terms(&focus::snapshot(target).snippets()))
            .unwrap_or_default();
        let cursor_text = target
            .as_ref()
            .filter(|_| polishing && settings.share_cursor_text)
            .and_then(|target| focus::text_around_cursor(target, focus::CURSOR_CONTEXT))
            .and_then(|(before, after)| CursorText::new(&before, &after));
        let tone_hint = target
            .as_ref()
            .filter(|_| dictating && settings.match_app_tone)
            .and_then(|target| AppCategory::from_app_id(&target.app_id))
            .map(AppCategory::tone_hint);
        let app_name = target.as_ref().and_then(|target| target.app_name.as_deref());
        let mut context = FocusContext::new(app_name, dictation::vocabulary_hints(dictionary, &focused_terms));
        context.cursor_text = cursor_text;
        context.tone_hint = tone_hint;
        context.fills_in_names = dictating;
        log::info!(
            "{} {}: field {}, {} words in it, cursor text {}, window {}",
            if subject.is_some() { "rewriting in" } else { "dictating into" },
            // which apps are used when is history as well
            app_name.filter(|_| settings.save_history).unwrap_or("an app"),
            if target.as_ref().is_some_and(|t| t.editable) { "editable" } else { "not editable" },
            focused_terms.len(),
            context.cursor_text.as_ref().map_or("not read".into(), |t| format!(
                "{}+{} chars",
                t.before().chars().count(),
                t.after().chars().count()
            )),
            if window.is_some() { "being read" } else { "not read" },
        );
        Self { target, subject, focused_terms, context, window: window.unwrap_or_default() }
    }

    /// For a recording made earlier, when only the app's name was kept.
    pub fn of_app(app_name: Option<&str>, settings: &Settings, dictionary: &[String]) -> Self {
        warm_connections(settings, settings.uses_language_model());
        let context = FocusContext::new(app_name, dictation::vocabulary_hints(dictionary, &[]));
        Self { target: None, subject: None, focused_terms: Vec::new(), context, window: WindowReading::default() }
    }

    /// The front window as read while the user spoke. The read is time-bounded, so this
    /// rarely waits.
    pub fn window(&self) -> Option<&WindowRead> {
        self.window.get()
    }
}

/// Opens the HTTPS connections the dictation will use while the user is still speaking. None before
/// the note on online services was read: nothing would be sent over them.
fn warm_connections(settings: &Settings, language_model: bool) {
    if !settings.cloud_notice_accepted {
        return;
    }
    match settings.recognition {
        RecognitionProvider::Local | RecognitionProvider::Apple => {}
        RecognitionProvider::Openai => cloud::warm(OpenAiTranscriber::ENDPOINT),
        RecognitionProvider::Openrouter => cloud::warm(OpenRouterTranscriber::ENDPOINT),
    }
    if language_model {
        cloud::warm(&settings.llm_base_url);
    }
}
