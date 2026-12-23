//! The steps after recording stops, in order. Recognizing and cleaning up may run for several
//! dictations at once; what comes of them is typed and shown one at a time, in the order they
//! were spoken. A cancelled dictation has left the line, and does nothing the user would see.

use std::sync::Arc;
use std::thread;
use std::time::{Duration, Instant};

use dictation::{FocusContext, WindowText};
use platform::focus::WindowRead;
use platform::insert::InsertOutcome;
use platform::permissions::{self, PermissionKind};
use speech::{RecognitionError, RecognitionRequest};
use tauri::{AppHandle, Manager};

use super::message::{Button, Cause, Message, Step, Why};
use super::place::place_for;
use super::polish;
use super::rewrite::{self, Subject};
use super::shared::Shared;
use super::take::Take;
use super::unless_it_panics;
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

/// `insists`: the user asked for this recording again, so it does hold something.
pub(super) fn run(app: &AppHandle, shared: &Arc<Shared>, job: u64, take: &Arc<Take>, insists: bool) {
    let _done = LeavesTheLine { shared, job };
    let done = unless_it_panics("a dictation", || work(app, shared, job, take, insists));
    if done.is_none() {
        fail(app, shared, job, take);
    }
}

/// An error in 道 itself, or in a library, ended the work on `take`. The recording is still good.
pub(super) fn fail(app: &AppHandle, shared: &Arc<Shared>, job: u64, take: &Arc<Take>) {
    if take.is_typed && shared.is_typing(job) {
        // it may have gone in or not, which the user can see
        shared.end(job, Some(Message::plain(Step::NotTyped).with(Button::Retry)), vec![Arc::clone(take)]);
    } else if shared.wait_turn(job) {
        let settings = app.state::<AppState>().settings();
        keep_failed(app, shared, job, take, &settings, Why::of("an error in Dao itself"));
    }
}

fn work(app: &AppHandle, shared: &Arc<Shared>, job: u64, take: &Arc<Take>, insists: bool) {
    take.at_end(); // noted now, before the user goes on elsewhere
    let settings = app.state::<AppState>().settings();
    if take.audio.is_silent() {
        shared.end(job, Some(silent()), Vec::new());
        return;
    }
    match hear(app, shared, job, take, &settings, insists) {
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
            None => deliver(app, shared, job, take, &settings, heard),
        },
        Err(error) => {
            let why = Why::of(&error.to_string());
            log::info!("recognition failed: {}", why.in_log());
            // in its turn, so History keeps the order spoken
            if shared.wait_turn(job) {
                keep_failed(app, shared, job, take, &settings, why);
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
    insists: bool,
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
        insists,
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
            log::info!("recognition failed: {}; trying once more", Why::of(&reason).in_log());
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
    take: &Arc<Take>,
    settings: &Settings,
    Heard { recognized, mut text, context }: Heard,
) {
    let mut warning = None;
    if settings.uses_language_model() {
        shared.update(|line| line.set_phase(job, Phase::Polishing));
        polish::Polished { text, warning } = polish::run(settings, &context, &text);
    }
    let item =
        HistoryItem { recognized: (recognized != text).then_some(recognized), text, ..HistoryItem::of(take, None) };
    let Some(overlaps) = shared.begin_typing(job, settings.save_history.then(|| item.clone())) else { return };
    if take.has_gap {
        warning = Some(Message::plain(Step::Interrupted));
    }
    if take.is_typed {
        // the watch would take this text for a correction of the last one
        crate::learning::stop();
        let target = place_for(take, overlaps);
        let keep_without_field = settings.keep_clipboard_without_target;
        match platform::insert::insert_text(&item.text, target.as_ref(), keep_without_field, overlaps) {
            InsertOutcome::Inserted => {
                if let Some(target) = target {
                    crate::learning::watch(app, target, item.text.clone());
                }
            }
            // where the text is matters more than how it was cleaned up
            InsertOutcome::Unsure => warning = Some(Message::plain(Step::MaybeTyped)),
            InsertOutcome::LeftOnClipboard => warning = Some(Message::plain(Step::Copied)),
            InsertOutcome::Failed(reason) => {
                let saved = keep(app, settings, &item);
                return not_typed(shared, job, take, saved, &reason);
            }
        }
    }
    keep(app, settings, &item);
    shared.end(job, warning, Vec::new());
}

/// Puts a finished dictation in History, and tells the windows of it. Whether it is safe there.
fn keep(app: &AppHandle, settings: &Settings, item: &HistoryItem) -> bool {
    let (saved, is_gone) = {
        let state = app.state::<AppState>();
        let mut history = state.history();
        // one that failed before is there already, and must not stay "failed"
        let belongs_there = settings.save_history || history.get(&item.id).is_some();
        (belongs_there && history.add(item.clone()), history.is_gone(&item.id))
    };
    // The windows would show again what the user has deleted meanwhile.
    if !is_gone {
        events::done(app, item);
    }
    saved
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
            let message = Message::new(Step::Rewrite, &reason);
            log::info!("not rewritten: {}", message.why.in_log());
            if message.why.needs_a_fix() {
                shared.end(job, Some(message), Vec::new());
            } else {
                shared.end(job, Some(message.with(Button::Retry)), vec![Arc::clone(take)]);
            }
            return;
        }
    };
    let item = HistoryItem {
        recognized: Some(heard.text),
        original: Some(subject.text().to_owned()),
        text,
        ..HistoryItem::of(take, None)
    };
    // the walkthrough's sample shows itself what became of it
    let to_history = settings.save_history && matches!(subject, Subject::Selected(_));
    if shared.begin_typing(job, to_history.then(|| item.clone())).is_none() {
        return;
    }
    crate::learning::stop();
    let app_id = take.capture.target.as_ref().map_or("", |target| &target.app_id);
    let outcome = rewrite::replace(settings, app_id, subject, &item.text);
    let saved = to_history && app.state::<AppState>().history().add(item.clone());
    events::done(app, &item);
    let message = match outcome {
        InsertOutcome::Inserted => take.has_gap.then(|| Message::plain(Step::Interrupted)),
        InsertOutcome::Unsure | InsertOutcome::LeftOnClipboard => Some(Message::plain(Step::NotReplaced)),
        InsertOutcome::Failed(reason) => return not_typed(shared, job, take, saved, &reason),
    };
    shared.end(job, message, Vec::new());
}

/// The text went nowhere. If it is not in History either, the recording is all there is.
fn not_typed(shared: &Arc<Shared>, job: u64, take: &Arc<Take>, saved: bool, reason: &str) {
    log::warn!("not typed: {reason}");
    let message = Message { saved, ..Message::plain(Step::NotTyped) };
    if saved {
        shared.end(job, Some(message), Vec::new());
    } else {
        shared.end(job, Some(message.with(Button::Retry)), vec![Arc::clone(take)]);
    }
}

/// Says what went wrong. The recording stays in History, or at hand while the capsule offers Retry.
/// What was said about a selection is only kept at hand: History has no selection to go with it.
fn keep_failed(app: &AppHandle, shared: &Arc<Shared>, job: u64, take: &Arc<Take>, settings: &Settings, why: Why) {
    let item = HistoryItem::of(take, Some(why.clone()));
    let (saved, kept, is_gone) = {
        let state = app.state::<AppState>();
        let mut history = state.history();
        // one retried from there stays there, whatever the setting is now
        let belongs_there = settings.save_history || history.get(&item.id).is_some();
        let saved = belongs_there && !take.is_rewrite() && history.add_failed(item.clone(), &take.audio);
        (saved, history.get(&item.id).cloned(), history.is_gone(&item.id))
    };
    let is_done = saved && kept.is_some_and(|kept| kept.failed.is_none());
    if is_done || (is_gone && !take.is_typed) {
        // another try, from the capsule or from History, succeeded meanwhile; or the user deleted
        // it there, and wants nothing more of it
        shared.end(job, None, Vec::new());
        return;
    }
    if saved {
        events::done(app, &item);
    }
    let message = Message { saved, ..Message::because(Step::Recognition, why) };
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
