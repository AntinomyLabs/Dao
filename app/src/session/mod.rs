//! One dictation from hotkey to inserted text.
//!
//! Actions (toggle, finish, cancel) go to one control thread and are handled in order, so the
//! hotkey never waits on the microphone and two quick taps cannot race. Turning a recording
//! into text runs on a thread of its own as plain sequential code.
//!
//! - `capture`: what is read when recording starts (the target field, words, screen text).
//! - `pipeline`: the steps after recording stops (recognize, fix spellings, polish, insert).
//! - `polish`: the optional language model step and its checks.

mod capture;
mod message;
mod pipeline;
mod polish;

pub use message::Message;

use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::{Arc, Mutex};
use std::thread;

use speech::Recorder;
use tauri::{AppHandle, Manager};

use crate::events::{self, Phase};
use crate::state::AppState;
use crate::windows;
use capture::Capture;

/// Starts, finishes and cancels dictations. At most one records at a time.
pub struct Dictations {
    actions: Sender<Action>,
    shared: Arc<Shared>,
}

enum Action {
    Toggle,
    Finish,
    Cancel,
}

/// What the control thread and a finishing dictation both see.
struct Shared {
    phase: Mutex<Phase>,
    /// Bumped on every start and cancel. A finishing dictation whose number is no longer
    /// current was cancelled and must not insert anything.
    generation: AtomicU64,
}

/// A dictation that is recording, handed to the pipeline when it stops.
struct Recording {
    generation: u64,
    recorder: Recorder,
    capture: Capture,
}

impl Dictations {
    pub fn new(app: AppHandle) -> Self {
        let shared = Arc::new(Shared { phase: Mutex::new(Phase::Idle), generation: AtomicU64::new(0) });
        let (actions, receiver) = mpsc::channel();
        let control_shared = Arc::clone(&shared);
        thread::Builder::new()
            .name("dictation-control".into())
            .spawn(move || control(&app, &control_shared, &receiver))
            .expect("could not start the dictation thread");
        Self { actions, shared }
    }

    /// The hotkey, the tray and the Home page's button: start when idle, finish when recording.
    pub fn toggle(&self) {
        let _ = self.actions.send(Action::Toggle);
    }

    pub fn finish(&self) {
        let _ = self.actions.send(Action::Finish);
    }

    /// Stops recording, or abandons a dictation being processed; nothing is inserted.
    pub fn cancel(&self) {
        let _ = self.actions.send(Action::Cancel);
    }

    pub fn phase(&self) -> Phase {
        self.shared.phase()
    }
}

fn control(app: &AppHandle, shared: &Arc<Shared>, actions: &Receiver<Action>) {
    let mut recording: Option<Recording> = None;
    for action in actions {
        match (action, shared.phase()) {
            (Action::Toggle, Phase::Idle) => recording = start(app, shared),
            (Action::Toggle | Action::Finish, Phase::Recording) => {
                if let Some(recording) = recording.take() {
                    shared.set_phase(Phase::Transcribing);
                    events::state(app, Phase::Transcribing, None);
                    let (app, shared) = (app.clone(), Arc::clone(shared));
                    thread::Builder::new()
                        .name("dictation".into())
                        .spawn(move || pipeline::run(&app, &shared, recording))
                        .expect("could not start the dictation thread");
                }
            }
            (Action::Cancel, _) => {
                shared.generation.fetch_add(1, Ordering::SeqCst);
                if let Some(recording) = recording.take() {
                    recording.recorder.cancel();
                }
                shared.set_phase(Phase::Idle);
                windows::hide_capsule(app);
                events::state(app, Phase::Idle, None);
            }
            // A tap while the last dictation is still being turned into text: ignored.
            _ => {}
        }
    }
}

fn start(app: &AppHandle, shared: &Shared) -> Option<Recording> {
    let generation = shared.generation.fetch_add(1, Ordering::SeqCst) + 1;
    let settings = app.state::<AppState>().settings();
    // The microphone opens first, so the first syllable is not lost to the reads below.
    let level_app = app.clone();
    let recorder =
        match Recorder::start(settings.input_device.as_deref(), move |level| events::level(&level_app, level)) {
            Ok(recorder) => recorder,
            Err(error) => {
                events::error(app, &error.to_string());
                return None;
            }
        };
    shared.set_phase(Phase::Recording);
    windows::show_capsule(app);
    events::state(app, Phase::Recording, None);
    // a correction being watched for would now see this dictation's text too
    crate::learning::stop();
    let capture = Capture::begin(&settings, &app.state::<AppState>().dictionary().texts());
    Some(Recording { generation, recorder, capture })
}

impl Shared {
    fn phase(&self) -> Phase {
        *self.phase.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
    }

    fn set_phase(&self, phase: Phase) {
        *self.phase.lock().unwrap_or_else(|poisoned| poisoned.into_inner()) = phase;
    }

    fn is_current(&self, generation: u64) -> bool {
        self.generation.load(Ordering::SeqCst) == generation
    }
}
