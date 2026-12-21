//! What is read when recording starts. The focused field is read at once (a few
//! milliseconds); the whole front window is read on a thread of its own while the user
//! speaks, within its own time budget, and collected when recording stops.

use std::thread::{self, JoinHandle};

use cloud::transcription::{OpenAiTranscriber, OpenRouterTranscriber};
use dictation::{AppCategory, CursorText, FocusContext};
use platform::focus::{self, FocusTarget, WindowRead};

use crate::settings::{AfterRecognition, RecognitionProvider, Settings};

pub(super) struct Capture {
    /// The field to insert into; `None` when nothing editable outside this app has focus.
    pub target: Option<FocusTarget>,
    /// Words from the focused field: recognition hints and spellings to fix toward.
    pub focused_terms: Vec<String>,
    /// What the language model may see. Window text is added when recording stops.
    pub context: FocusContext,
    window: Option<JoinHandle<WindowRead>>,
}

impl Capture {
    /// `dictionary`: the user's terms, which the language model hears about first.
    pub fn begin(settings: &Settings, dictionary: &[String]) -> Self {
        warm_connections(settings);
        // Our own windows are never a target: the capsule and settings are not where text goes.
        let target = focus::focused_target().filter(|target| !target.is_own_app());
        let polishing = settings.uses_language_model();
        let dictating = settings.after_recognition == AfterRecognition::Dictate;

        let reads_window = settings.use_window_words || (polishing && settings.share_window_text);
        let window =
            target.clone().filter(|_| reads_window).map(|target| thread::spawn(move || focus::read_window(&target)));

        let focused_terms = target
            .as_ref()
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
            "dictating into {}: field {}, {} words in it, cursor text {}, window {}",
            app_name.unwrap_or("nothing editable"),
            if target.as_ref().is_some_and(|t| t.editable) { "editable" } else { "not editable" },
            focused_terms.len(),
            context.cursor_text.as_ref().map_or("not read".into(), |t| format!(
                "{}+{} chars",
                t.before().chars().count(),
                t.after().chars().count()
            )),
            if window.is_some() { "being read" } else { "not read" },
        );
        Self { target, focused_terms, context, window }
    }

    /// The front window as read while the user spoke. The read is time-bounded, so this
    /// rarely waits.
    pub fn take_window(&mut self) -> Option<WindowRead> {
        self.window.take()?.join().ok()
    }
}

/// Opens the HTTPS connections the dictation will use while the user is still speaking.
fn warm_connections(settings: &Settings) {
    match settings.recognition {
        RecognitionProvider::Local | RecognitionProvider::Apple => {}
        RecognitionProvider::Openai => cloud::warm(OpenAiTranscriber::ENDPOINT),
        RecognitionProvider::Openrouter => cloud::warm(OpenRouterTranscriber::ENDPOINT),
    }
    if settings.uses_language_model() {
        cloud::warm(&settings.llm_base_url);
    }
}
