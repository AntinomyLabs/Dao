//! One dictation from hotkey to inserted text.
//!
//! Actions (toggle, finish, cancel, take back) go to one control thread and are handled in
//! order, so the hotkey never waits on the microphone and two quick taps cannot race. Turning a
//! recording into text runs on a thread of its own as plain sequential code, so the next
//! recording can start meanwhile; the texts still go in one at a time, in the order spoken.
//!
//! - `capture`: what is read when recording starts (the target field, words, screen text).
//! - `take`: a finished recording with its capture, kept until its text is in.
//! - `line`: the rules for several dictations at once, and for what the capsule says.
//! - `shared`: `line` between threads, and showing it.
//! - `pipeline`: the steps after recording stops (recognize, fix spellings, polish, insert).
//! - `polish`: the optional language model step and its checks.

mod capture;
mod line;
mod message;
mod pipeline;
mod polish;
mod shared;
mod take;

pub use message::{Cause, Message, Why};
pub use take::Take;

use std::sync::Arc;
use std::sync::mpsc::{self, Receiver, Sender};
use std::thread;
use std::time::{Duration, Instant};

use speech::Recorder;
use tauri::{AppHandle, Manager};

use crate::events::{self, Phase};
use crate::state::AppState;
use capture::Capture;
use message::Step;
use shared::Shared;

/// Shorter recordings are taken as an accidental tap and dropped.
const MIN_SECONDS: f32 = 0.3;
/// Cancelling a shorter recording loses nothing worth an Undo.
const WORTH_KEEPING: Duration = Duration::from_secs(1);

/// Starts, finishes and cancels dictations. At most one records at a time.
pub struct Dictations {
    app: AppHandle,
    actions: Sender<Action>,
    shared: Arc<Shared>,
}

enum Action {
    /// With when it was asked for.
    Toggle(Instant),
    Finish,
    Cancel,
    TakeBack,
    /// The app quits: hand over the recording under way, if there is one.
    HandOver(Sender<Take>),
}

/// A dictation that is recording.
struct Recording {
    started: Instant,
    recorder: Recorder,
    capture: Capture,
}

impl Dictations {
    pub fn new(app: AppHandle) -> Self {
        let shared = Arc::new(Shared::new(app.clone()));
        let (actions, receiver) = mpsc::channel();
        let (control_app, control_shared) = (app.clone(), Arc::clone(&shared));
        thread::Builder::new()
            .name("dictation-control".into())
            .spawn(move || control(&control_app, &control_shared, &receiver))
            .expect("could not start the dictation thread");
        Self { app, actions, shared }
    }

    /// The hotkey, the tray and the Home page's button: finish when recording, else start, even
    /// while earlier dictations are still being turned into text.
    pub fn toggle(&self) {
        let _ = self.actions.send(Action::Toggle(Instant::now()));
    }

    pub fn finish(&self) {
        let _ = self.actions.send(Action::Finish);
    }

    /// Stops recording, or else abandons the dictations being turned into text; nothing is
    /// inserted. The capsule offers to undo it for a few seconds.
    pub fn cancel(&self) {
        let _ = self.actions.send(Action::Cancel);
    }

    /// The capsule's button, Undo or Retry: turns the recordings it stands for into text again.
    pub fn take_back(&self) {
        let _ = self.actions.send(Action::TakeBack);
    }

    /// Recognizes a failed dictation from History again. Returns once that is done or cancelled.
    pub fn retry(&self, take: Take) {
        let take = Arc::new(take);
        let job = self.shared.update(|line| {
            // the capsule may still be saying that this one failed
            line.stop_offering(|other| other.id == take.id);
            line.join(Arc::clone(&take))
        });
        work_on(&self.app, &self.shared, job, take);
        self.shared.wait_done(job);
    }

    /// What the windows show now, for a page that opens in the middle.
    pub fn state(&self) -> (Phase, Option<Message>) {
        self.shared.state()
    }

    /// The app quits: what was spoken and not typed yet, the recording under way included.
    pub fn unfinished(&self) -> Vec<Arc<Take>> {
        let mut takes = self.shared.unfinished();
        let (sender, receiver) = mpsc::channel();
        let _ = self.actions.send(Action::HandOver(sender));
        // the control thread may be busy with the microphone, or waiting for the main thread,
        // which is the one asking here
        takes.extend(receiver.recv_timeout(Duration::from_millis(800)).ok().map(Arc::new));
        takes
    }
}

fn control(app: &AppHandle, shared: &Arc<Shared>, actions: &Receiver<Action>) {
    let mut recording: Option<Recording> = None;
    for action in actions {
        match action {
            Action::Toggle(_) if recording.is_none() => recording = start(app, shared),
            // Tapped again while the microphone was still opening, which some take a while for:
            // the user is waiting for it to start, not done.
            Action::Toggle(at) if recording.as_ref().is_some_and(|recording| at < recording.started) => {}
            Action::Toggle(_) | Action::Finish => {
                if let Some(recording) = recording.take() {
                    finish(app, shared, recording);
                }
            }
            Action::Cancel => match recording.take() {
                Some(recording) => discard(shared, recording),
                None => shared.update(|line| {
                    let takes = line.cancel();
                    if !takes.is_empty() {
                        line.say(Message::cancelled(), takes);
                    }
                }),
            },
            Action::HandOver(to) => {
                if let Some(Recording { recorder, capture, .. }) = recording.take() {
                    let _ = to.send(Take::new(recorder.finish(), capture));
                }
            }
            Action::TakeBack => {
                let jobs = shared.update(|line| {
                    let takes = line.take_back();
                    takes.into_iter().map(|take| (line.join(Arc::clone(&take)), take)).collect::<Vec<_>>()
                });
                for (job, take) in jobs {
                    work_on(app, shared, job, take);
                }
            }
        }
    }
}

fn start(app: &AppHandle, shared: &Arc<Shared>) -> Option<Recording> {
    let settings = app.state::<AppState>().settings();
    // The microphone opens first, so the first syllable is not lost to the reads below.
    let level_app = app.clone();
    let recorder =
        match Recorder::start(settings.input_device.as_deref(), move |level| events::level(&level_app, level)) {
            Ok(recorder) => recorder,
            Err(error) => {
                log::warn!("recording did not start: {error}");
                shared.update(|line| line.say(Message::new(Step::Microphone, &error.to_string()), Vec::new()));
                return None;
            }
        };
    let started = Instant::now();
    shared.update(|line| line.start_recording());
    // a correction being watched for would now see this dictation's text too
    crate::learning::stop();
    let state = app.state::<AppState>();
    let capture = Capture::begin(&settings, &state.dictionary().texts());
    if settings.save_history {
        state.slow_apps().keep(platform::focus::slow_apps());
    }
    Some(Recording { started, recorder, capture })
}

fn finish(app: &AppHandle, shared: &Arc<Shared>, recording: Recording) {
    let spoken_for = recording.started.elapsed();
    let recorded = recording.recorder.finish();
    if recorded.audio.seconds() < MIN_SECONDS {
        return shared.update(|line| {
            line.stop_recording();
            // no accidental tap: the microphone was open and nothing came out of it
            if spoken_for > WORTH_KEEPING {
                line.say(Message::plain(Step::Silent), Vec::new());
            }
        });
    }
    let take = Arc::new(Take::new(recorded, recording.capture));
    let job = shared.update(|line| {
        line.stop_recording();
        line.join(Arc::clone(&take))
    });
    work_on(app, shared, job, take);
}

/// Cancels a recording. One long enough to miss stays at hand while the capsule offers Undo.
fn discard(shared: &Arc<Shared>, recording: Recording) {
    if recording.started.elapsed() < WORTH_KEEPING {
        recording.recorder.cancel();
        return shared.update(|line| line.stop_recording());
    }
    let take = Take::new(recording.recorder.finish(), recording.capture);
    shared.update(|line| {
        line.stop_recording();
        line.say(Message::cancelled(), vec![Arc::new(take)]);
    });
}

fn work_on(app: &AppHandle, shared: &Arc<Shared>, job: u64, take: Arc<Take>) {
    let (app, shared) = (app.clone(), Arc::clone(shared));
    thread::Builder::new()
        .name("dictation".into())
        .spawn(move || pipeline::run(&app, &shared, job, &take))
        .expect("could not start the dictation thread");
}
