//! The steps after recording stops, in order. Each step checks that the dictation was not
//! cancelled before doing anything the user would see.

use std::thread;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use dictation::WindowText;
use platform::focus::{self, FocusTarget};
use speech::RecognitionRequest;
use tauri::{AppHandle, Manager};

use super::message::{Message, Step};
use super::{Recording, Shared, polish};
use crate::events::{self, Phase};
use crate::state::AppState;
use crate::stores::HistoryItem;
use crate::windows;

/// Shorter recordings are taken as an accidental tap and dropped.
const MIN_SECONDS: f32 = 0.3;
/// How long a message stays in the capsule after insertion.
const MESSAGE_TIME: Duration = Duration::from_millis(3_200);

pub(super) fn run(app: &AppHandle, shared: &Shared, mut recording: Recording) {
    let state = app.state::<AppState>();
    let settings = state.settings();
    let generation = recording.generation;
    let audio = recording.recorder.finish();
    if audio.seconds() < MIN_SECONDS {
        return end(app, shared, generation, None);
    }

    // Words from the screen: hints for recognition and spellings to fix toward.
    let capture = &mut recording.capture;
    let window = capture.take_window();
    let window_terms = match (&window, settings.use_window_words) {
        (Some(window), true) => dictation::terms::window_terms(&window.texts, dictation::terms::WINDOW_TERM_LIMIT),
        _ => Vec::new(),
    };
    if settings.uses_language_model() && settings.share_window_text {
        capture.context.window_text = window.as_ref().and_then(|w| WindowText::new(w.title.as_deref(), &w.texts));
    }
    let dictionary = state.dictionary().texts();
    let hints = dictation::recognition_hints(
        &dictionary,
        &capture.focused_terms,
        &window_terms,
        dictation::RECOGNITION_HINT_LIMIT,
    );
    if let Some(window) = &window {
        let chars: usize = window.texts.iter().map(|text| text.chars().count()).sum();
        log::info!(
            "window: {} texts, {chars} chars from {} elements{}; {} words from it, {} hints for recognition, window text {}",
            window.texts.len(),
            window.visited,
            if window.stopped_early { ", cut short" } else { "" },
            window_terms.len(),
            hints.len(),
            if capture.context.window_text.is_some() { "sent to the language model" } else { "kept here" },
        );
    }

    let recognized = state.recognizers.for_settings(&settings, &state.dirs.models).and_then(|recognizer| {
        recognizer.recognize(
            &audio,
            &RecognitionRequest {
                language: settings.language,
                hints: &hints,
                app_name: capture.context.app_name.as_deref(),
            },
        )
    });
    let recognized = match recognized {
        Ok(text) if !text.trim().is_empty() => text,
        Ok(_) => return end(app, shared, generation, Some(&Message::plain(Step::NoSpeech))),
        Err(error) => {
            log::info!("recognition failed: {error}");
            return end(app, shared, generation, Some(&Message::new(Step::Recognition, &error.to_string())));
        }
    };
    if !shared.is_current(generation) {
        return;
    }

    let dictionary_terms: Vec<&str> = dictionary.iter().map(String::as_str).collect();
    let screen_terms: Vec<&str> = capture.focused_terms.iter().chain(&window_terms).map(String::as_str).collect();
    let heard = state.dictionary().heard();
    let heard: Vec<(&str, &str)> = heard.iter().map(|(heard, written)| (heard.as_str(), written.as_str())).collect();
    let taught = dictation::vocabulary::replace_heard(&recognized, &heard).text;
    let corrected =
        dictation::vocabulary::correct(&taught, &dictionary_terms, &screen_terms, platform::spelling::is_known_word)
            .text;

    let mut warning = None;
    let text = if settings.uses_language_model() {
        shared.set_phase(Phase::Polishing);
        events::state(app, Phase::Polishing, None);
        let polished = polish::run(&settings, &capture.context, &corrected);
        warning = polished.warning;
        polished.text
    } else {
        corrected
    };
    if !shared.is_current(generation) {
        return;
    }

    shared.set_phase(Phase::Inserting);
    events::state(app, Phase::Inserting, None);
    // The capsule never has focus, but hiding it first keeps it out of any screenshot or
    // focus change the paste may cause.
    windows::hide_capsule(app);
    let target = insertion_target(capture.target.as_ref());
    let outcome = platform::insert::insert_text(&text, target.as_ref(), settings.keep_clipboard_without_target);
    match (outcome, target) {
        (platform::insert::InsertOutcome::Inserted, Some(target)) => crate::learning::watch(app, target, text.clone()),
        (platform::insert::InsertOutcome::LeftOnClipboard, _) => {
            warning.get_or_insert_with(|| Message::plain(Step::Copied));
        }
        _ => {}
    }

    let item = HistoryItem {
        id: uuid::Uuid::new_v4().to_string(),
        at: now_millis(),
        recognized: (recognized != text).then_some(recognized),
        text,
        app: capture.context.app_name.clone(),
        seconds: audio.seconds(),
    };
    if settings.save_history {
        state.history().add(item.clone());
    }
    events::done(app, &item);
    end(app, shared, generation, warning.as_ref());
}

/// Back to idle. A message stays in the capsule for a moment; otherwise it hides at once.
fn end(app: &AppHandle, shared: &Shared, generation: u64, message: Option<&Message>) {
    if !shared.is_current(generation) {
        return; // Cancelled: the cancel already reset everything.
    }
    shared.set_phase(Phase::Idle);
    events::state(app, Phase::Idle, message);
    match message {
        None => windows::hide_capsule(app),
        Some(_) => {
            windows::show_capsule(app);
            thread::sleep(MESSAGE_TIME);
            // Hide unless a new dictation started meanwhile.
            if shared.is_current(generation) && shared.phase() == Phase::Idle {
                windows::hide_capsule(app);
            }
        }
    }
}

/// Where the text goes: the field focused now if it takes text (the user may have moved on
/// while speaking), else the field focused at the start if it still takes text, else
/// whatever is in front now.
fn insertion_target(at_start: Option<&FocusTarget>) -> Option<FocusTarget> {
    let now = focus::focused_target().filter(|target| !target.is_own_app());
    match (now, at_start) {
        (Some(now), _) if now.editable => Some(now),
        (_, Some(start)) if focus::is_editable(start) => Some(start.clone()),
        (now, _) => now,
    }
}

fn now_millis() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_millis() as u64)
}
