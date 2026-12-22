//! The steps after recording stops, in order. Recognizing and cleaning up may run for several
//! dictations at once; what comes of them is typed and shown one at a time, in the order they
//! were spoken. A cancelled dictation has left the line, and does nothing the user would see.

use std::sync::Arc;
use std::thread;
use std::time::{Duration, Instant};

use dictation::{FocusContext, WindowText};
use platform::focus::{self, FocusTarget, WindowRead};
use platform::insert::InsertOutcome;
use platform::permissions::{self, PermissionKind};
use speech::{RecognitionError, RecognitionRequest};
use tauri::{AppHandle, Manager};

use super::message::{Button, Cause, Message, Step, Why};
use super::polish;
use super::rewrite::{self, Subject};
use super::shared::Shared;
use super::take::Take;
use crate::events::{self, Phase};
use crate::settings::Settings;
use crate::state::AppState;
use crate::stores::HistoryItem;

/// A failure this soon is worth another try: the connection broke or the service was busy. A
/// later one has kept the user waiting long enough to be told instead. A connection that died
/// without a word (another network, sleep) is noticed within this time, see `cloud::http`.
const SOON: Duration = Duration::from_secs(9);
/// Before that second try.
const PAUSE: Duration = Duration::from_millis(500);
/// A recording this long in which nothing was heard may still hold something: offer Retry.
const SURELY_SPOKEN: f32 = 2.0;

/// What was said.
struct Heard {
    /// As recognized, before any fixes.
    recognized: String,
    /// With the spellings of known words fixed.
    text: String,
    /// What a language model may know besides.
    context: FocusContext,
}

pub(super) fn run(app: &AppHandle, shared: &Arc<Shared>, job: u64, take: &Arc<Take>) {
    let _done = LeavesTheLine { shared, job };
    // Where the user was when they finished speaking; they may go on elsewhere meanwhile.
    let at_end = focus::focused_target().filter(|target| target.editable && !target.is_own_app());
    let settings = app.state::<AppState>().settings();
    if take.audio.is_silent() {
        shared.end(job, Some(silent()), Vec::new());
        return;
    }
    match hear(app, shared, job, take, &settings) {
        Ok(_) if !shared.holds(job) => {} // cancelled: no one waits for the rest
        Ok(heard) if heard.text.trim().is_empty() => {
            let message = Message::plain(Step::NoSpeech);
            if take.audio.seconds() < SURELY_SPOKEN {
                shared.end(job, Some(message), Vec::new());
            } else {
                shared.end(job, Some(message.with(Button::Retry)), vec![Arc::clone(take)]);
            }
        }
        Ok(heard) => match &take.capture.subject {
            Some(subject) => rewrite_subject(app, shared, job, take, subject, &settings, heard),
            None => deliver(app, shared, job, take, at_end.as_ref(), &settings, heard),
        },
        Err(error) => {
            log::info!("recognition failed: {error}");
            // in its turn, so History keeps the order spoken
            if shared.wait_turn(job) {
                keep_failed(app, shared, job, take, &settings, &error.to_string());
            }
        }
    }
}

/// Recognizes, and fixes spellings.
fn hear(
    app: &AppHandle,
    shared: &Arc<Shared>,
    job: u64,
    take: &Take,
    settings: &Settings,
) -> Result<Heard, RecognitionError> {
    let state = app.state::<AppState>();
    let capture = &take.capture;

    // Words from the screen: hints for recognition and spellings to fix toward.
    let window = capture.window();
    let window_terms = match window {
        Some(window) if settings.use_window_words => {
            dictation::terms::window_terms(&window.texts, dictation::terms::WINDOW_TERM_LIMIT)
        }
        _ => Vec::new(),
    };
    let mut context = capture.context.clone();
    if settings.uses_language_model() && settings.share_window_text && !take.is_rewrite() {
        context.window_text = window.and_then(|w| WindowText::new(w.title.as_deref(), &w.texts));
    }
    let dictionary = state.dictionary().texts();
    let hints = dictation::recognition_hints(
        &dictionary,
        &capture.focused_terms,
        &window_terms,
        dictation::RECOGNITION_HINT_LIMIT,
    );
    if let Some(window) = window {
        log_window(window, window_terms.len(), hints.len(), &context);
    }

    let request = RecognitionRequest {
        language: settings.language,
        hints: &hints,
        app_name: capture.context.app_name.as_deref(),
        is_wanted: &|| shared.holds(job),
    };
    let recognized = recognize(app, shared, job, take, settings, &request)?;
    if recognized.trim().is_empty() {
        return Ok(Heard { text: recognized.clone(), recognized, context });
    }

    let dictionary_terms: Vec<&str> = dictionary.iter().map(String::as_str).collect();
    let screen_terms: Vec<&str> = capture.focused_terms.iter().chain(&window_terms).map(String::as_str).collect();
    let heard = state.dictionary().heard();
    let heard: Vec<(&str, &str)> = heard.iter().map(|(heard, written)| (heard.as_str(), written.as_str())).collect();
    let taught = dictation::vocabulary::replace_heard(&recognized, &heard).text;
    let text =
        dictation::vocabulary::correct(&taught, &dictionary_terms, &screen_terms, platform::spelling::is_known_word)
            .text;
    Ok(Heard { recognized, text, context })
}

/// Recognizes, and tries once more after a failure that came soon and may pass.
fn recognize(
    app: &AppHandle,
    shared: &Arc<Shared>,
    job: u64,
    take: &Take,
    settings: &Settings,
    request: &RecognitionRequest<'_>,
) -> Result<String, RecognitionError> {
    let state = app.state::<AppState>();
    let recognizer = state.recognizers.for_settings(settings, &state.dirs.models)?;
    let started = Instant::now();
    match recognizer.recognize(&take.audio, request) {
        Err(RecognitionError::Transient(reason)) if started.elapsed() < SOON => {
            log::info!("recognition failed: {reason}; trying once more");
            thread::sleep(PAUSE);
            // Alone this time: services also refuse a request because another is under way.
            if !shared.wait_turn(job) {
                return Err(RecognitionError::Transient(reason));
            }
            recognizer.recognize(&take.audio, request)
        }
        result => result,
    }
}

/// Cleans the text up if asked to, types it when its turn comes, and keeps it in History.
fn deliver(
    app: &AppHandle,
    shared: &Arc<Shared>,
    job: u64,
    take: &Take,
    at_end: Option<&FocusTarget>,
    settings: &Settings,
    Heard { recognized, mut text, context }: Heard,
) {
    let mut warning = None;
    if settings.uses_language_model() {
        shared.update(|line| line.set_phase(job, Phase::Polishing));
        polish::Polished { text, warning } = polish::run(settings, &context, &text);
    }
    let Some(overlaps) = shared.begin_typing(job) else { return };
    if take.has_gap {
        warning = Some(Message::plain(Step::Interrupted));
    }
    if take.is_typed {
        // the watch would take this text for a correction of the last one
        crate::learning::stop();
        let target = insertion_target(at_end.filter(|_| overlaps), take.capture.target.as_ref());
        match platform::insert::insert_text(&text, target.as_ref(), settings.keep_clipboard_without_target) {
            InsertOutcome::Inserted => {
                if let Some(target) = target {
                    crate::learning::watch(app, target, text.clone());
                }
            }
            // where the text is matters more than how it was cleaned up
            InsertOutcome::Unsure => warning = Some(Message::plain(Step::MaybeTyped)),
            InsertOutcome::LeftOnClipboard => warning = Some(Message::plain(Step::Copied)),
            InsertOutcome::Failed(reason) => warning = Some(not_typed(settings, &reason)),
        }
    }
    let item =
        HistoryItem { recognized: (recognized != text).then_some(recognized), text, ..HistoryItem::of(take, None) };
    // one retried from History is there already, and must not stay "failed"
    if settings.save_history || !take.is_typed {
        app.state::<AppState>().history().add(item.clone());
    }
    events::done(app, &item);
    shared.end(job, warning, Vec::new());
}

/// Changes the selected text as told when its turn comes, and keeps both versions in History.
fn rewrite_subject(
    app: &AppHandle,
    shared: &Arc<Shared>,
    job: u64,
    take: &Arc<Take>,
    subject: &Subject,
    settings: &Settings,
    heard: Heard,
) {
    shared.update(|line| line.set_phase(job, Phase::Rewriting));
    let text = match rewrite::run(settings, &heard.context, subject.text(), &heard.text) {
        Ok(text) if text != subject.text() => text,
        Ok(_) => {
            log::info!("rewrite: the answer is the text as it was");
            shared.end(job, Some(Message::plain(Step::Unchanged)), Vec::new());
            return;
        }
        Err(reason) => {
            log::info!("not rewritten: {reason}");
            let message = Message::new(Step::Rewrite, &reason);
            if message.why.needs_a_fix() {
                shared.end(job, Some(message), Vec::new());
            } else {
                shared.end(job, Some(message.with(Button::Retry)), vec![Arc::clone(take)]);
            }
            return;
        }
    };
    if shared.begin_typing(job).is_none() {
        return;
    }
    crate::learning::stop();
    let app_id = take.capture.target.as_ref().map_or("", |target| &target.app_id);
    let outcome = rewrite::replace(settings, app_id, subject, &text);
    log::info!("rewrite: {outcome:?}");
    let message = match outcome {
        InsertOutcome::Inserted => take.has_gap.then(|| Message::plain(Step::Interrupted)),
        InsertOutcome::Unsure | InsertOutcome::LeftOnClipboard => Some(Message::plain(Step::NotReplaced)),
        InsertOutcome::Failed(reason) => Some(not_typed(settings, &reason)),
    };
    let item = HistoryItem {
        recognized: Some(heard.text),
        original: Some(subject.text().to_owned()),
        text,
        ..HistoryItem::of(take, None)
    };
    if settings.save_history && matches!(subject, Subject::Selected(_)) {
        app.state::<AppState>().history().add(item.clone());
    }
    events::done(app, &item);
    shared.end(job, message, Vec::new());
}

fn not_typed(settings: &Settings, reason: &str) -> Message {
    log::warn!("not typed: {reason}");
    Message { saved: settings.save_history, ..Message::plain(Step::NotTyped) }
}

/// Says what went wrong. The recording stays in History, or at hand while the capsule offers Retry.
/// What was said about a selection is only kept at hand: History has no selection to go with it.
fn keep_failed(app: &AppHandle, shared: &Arc<Shared>, job: u64, take: &Arc<Take>, settings: &Settings, reason: &str) {
    let message = Message::new(Step::Recognition, reason);
    let item = HistoryItem::of(take, Some(message.why.clone()));
    let to_history = settings.save_history && !take.is_rewrite();
    let saved = to_history && app.state::<AppState>().history().add_failed(item.clone(), &take.audio);
    if saved {
        let kept = app.state::<AppState>().history().get(&item.id).cloned();
        if kept.is_some_and(|kept| kept.failed.is_none()) {
            // another try, from the capsule or from History, succeeded meanwhile
            shared.end(job, None, Vec::new());
            return;
        }
        events::done(app, &item);
    }
    let message = Message { saved, ..message };
    // Without a place in History, this is the only chance to try again.
    if saved && message.why.needs_a_fix() {
        shared.end(job, Some(message), Vec::new());
    } else {
        shared.end(job, Some(message.with(Button::Retry)), vec![Arc::clone(take)]);
    }
}

/// A recording without any sound: most likely the wrong microphone, a muted one, or no permission.
fn silent() -> Message {
    log::info!("the recording is silent; nothing was sent");
    if permissions::check(PermissionKind::Microphone).is_ok() {
        return Message::plain(Step::Silent);
    }
    Message::because(Step::Silent, Why { cause: Cause::MicrophoneNotAllowed, detail: String::new() })
}

/// However a dictation ends, those behind it in the line must not wait for it.
struct LeavesTheLine<'a> {
    shared: &'a Arc<Shared>,
    job: u64,
}

impl Drop for LeavesTheLine<'_> {
    fn drop(&mut self) {
        if self.shared.holds(self.job) {
            self.shared.end(self.job, None, Vec::new());
        }
    }
}

/// Where the text goes: the field focused now if it takes text (the user may have moved on
/// while speaking), else the field focused at the start if it still takes text, else
/// whatever is in front now. `at_end`, the field focused when they finished speaking, comes
/// first where it is given: another dictation was under way, and the field focused now may be
/// meant for that one. Two replies must not end up in one chat.
fn insertion_target(at_end: Option<&FocusTarget>, at_start: Option<&FocusTarget>) -> Option<FocusTarget> {
    if let Some(target) = at_end.filter(|target| focus::is_editable(target)) {
        return Some(target.clone());
    }
    let now = focus::focused_target().filter(|target| !target.is_own_app());
    match (now, at_start) {
        (Some(now), _) if now.editable => Some(now),
        (_, Some(start)) if focus::is_editable(start) => Some(start.clone()),
        (now, _) => now,
    }
}

fn log_window(window: &WindowRead, words: usize, hints: usize, context: &FocusContext) {
    let chars: usize = window.texts.iter().map(|text| text.chars().count()).sum();
    log::info!(
        "window: {} texts, {chars} chars from {} elements{}; {words} words from it, {hints} hints for recognition, window text {}",
        window.texts.len(),
        window.visited,
        if window.stopped_early { ", cut short" } else { "" },
        if context.window_text.is_some() { "sent to the language model" } else { "kept here" },
    );
}
