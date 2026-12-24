//! One dictation from hotkey to inserted text, or one rewrite: the same recording and recognition,
//! where what is said tells how to change the text the user selected.
//!
//! Actions (tap, finish, cancel, take back) go to one control thread and are handled in
//! order, so the hotkey never waits on the microphone and two quick taps cannot race. Turning a
//! recording into text runs on a thread of its own as plain sequential code, so the next
//! recording can start meanwhile; the texts still go in one at a time, in the order spoken.
//!
//! - `capture`: what is read when recording starts (the target field, words, screen text).
//! - `take`: a finished recording with its capture, kept until its text is in.
//! - `line`: the rules for several dictations at once, and for what the capsule says.
//! - `shared`: `line` between threads, and showing it.
//! - `pipeline`: the steps after recording stops (recognize, fix spellings, polish, insert).
//! - `place`: which field the text goes into.
//! - `polish`: the optional language model step and its checks.
//! - `rewrite`: the selection, the language model step that changes it, and putting it back.
//! - `language_model`: the model both ask.

mod capture;
mod language_model;
mod line;
mod message;
mod pipeline;
mod place;
mod polish;
mod rewrite;
mod shared;
mod take;

pub use message::{Cause, Message, Why};
pub use take::Take;

use std::panic::{self, AssertUnwindSafe};
use std::sync::Arc;
use std::sync::mpsc::{self, Receiver, Sender};
use std::thread;
use std::time::{Duration, Instant};

use platform::quiet::{self, Quiet};
use speech::Recorder;
use tauri::{AppHandle, Manager};

use crate::events::{self, DictationState};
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
    /// With when it was asked for. Whatever records ends on either.
    Tap(Purpose, Instant),
    Finish,
    Cancel,
    TakeBack,
    /// The app quits: hand over the recording under way, if there is one.
    HandOver(Sender<Take>),
}

/// What a recording is for.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Purpose {
    /// To be typed.
    Dictate,
    /// To say how to change the selected text.
    Rewrite,
}

/// A dictation that is recording.
struct Recording {
    started: Instant,
    recorder: Recorder,
    capture: Capture,
    /// Other sound is off until the recording is over.
    _quiet: Option<Quiet>,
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
        let _ = self.actions.send(Action::Tap(Purpose::Dictate, Instant::now()));
    }

    /// The rewrite key: finish when recording, else listen to how the selected text should change.
    pub fn toggle_rewrite(&self) {
        let _ = self.actions.send(Action::Tap(Purpose::Rewrite, Instant::now()));
    }

    pub fn finish(&self) {
        let _ = self.actions.send(Action::Finish);
    }

    /// Stops recording, or else abandons the dictations being turned into text; nothing is
    /// inserted. The capsule offers to undo it for a few seconds.
    pub fn cancel(&self) {
        let _ = self.actions.send(Action::Cancel);
    }

    /// A text was copied from the tray's menu, or was not. The capsule says so: a menu is gone after
    /// the click, and nothing else would show that it did anything.
    pub fn say_copied(&self, copied: Result<(), String>) {
        let message = match copied {
            Ok(()) => Message::plain(Step::CopiedAgain),
            Err(error) => Message::new(Step::NotCopied, &error),
        };
        self.shared.update(|line| line.say(message, Vec::new()));
    }

    /// The capsule's button, Undo or Retry: turns the recordings it stands for into text again.
    pub fn take_back(&self) {
        let _ = self.actions.send(Action::TakeBack);
    }

    /// Recognizes a failed dictation from History again. Returns once that is done or cancelled.
    /// One that is being recognized again already is only waited for.
    pub fn retry(&self, take: Take) {
        let take = Arc::new(take);
        let (job, is_new) = self.shared.update(|line| {
            // the capsule may still be saying that this one failed
            line.stop_offering(|other| other.id == take.id);
            match line.find(|other| other.id == take.id) {
                Some(job) => (job, false),
                None => (line.join(Arc::clone(&take)), true),
            }
        });
        if is_new {
            work_on(&self.app, &self.shared, job, take, true);
        }
        self.shared.wait_done(job);
    }

    /// What the windows show now, for a page that opens in the middle.
    pub fn state(&self) -> DictationState {
        self.shared.state()
    }

    /// The app quits: what was spoken and not typed yet, the recording under way included. Not
    /// what was said about a selection: without that it means nothing. A text being typed at this
    /// moment goes to History here: the app may be gone before its own thread gets to that.
    pub fn unfinished(&self) -> Vec<Arc<Take>> {
        let (sender, receiver) = mpsc::channel();
        let _ = self.actions.send(Action::HandOver(sender));
        // the control thread may be busy with the microphone, or waiting for the main thread,
        // which is the one asking here
        let recording = receiver.recv_timeout(Duration::from_millis(800)).ok().map(Arc::new);
        // Read after that: a recording that was just being stopped is in line by now.
        let (mut takes, texts) = self.shared.unfinished();
        for text in texts {
            self.app.state::<AppState>().history().add(text);
        }
        takes.extend(recording);
        takes.retain(|take| !take.is_rewrite());
        takes
    }
}

/// Runs `work`; `None` if it panicked, which is an error in 道 or in a library. The log says only
/// that it happened: a panic's own words may quote what was said.
fn unless_it_panics<R>(what: &str, work: impl FnOnce() -> R) -> Option<R> {
    let done = panic::catch_unwind(AssertUnwindSafe(work)).ok();
    if done.is_none() {
        log::error!("{what} ended in a panic");
    }
    done
}

fn control(app: &AppHandle, shared: &Arc<Shared>, actions: &Receiver<Action>) {
    let mut recording: Option<Recording> = None;
    for action in actions {
        // One action that goes wrong must not leave the keys dead for all that follow.
        if unless_it_panics("starting or stopping", || act(app, shared, &mut recording, action)).is_none() {
            // dropped, it lets go of the microphone and gives other sound back
            recording = None;
            shared.update(|line| line.lose_recording());
        }
    }
}

fn act(app: &AppHandle, shared: &Arc<Shared>, recording: &mut Option<Recording>, action: Action) {
    match action {
        Action::Tap(purpose, _) if recording.is_none() => *recording = start(app, shared, purpose),
        // Tapped again while the microphone was still opening, which some take a while for:
        // the user is waiting for it to start, not done.
        Action::Tap(_, at) if recording.as_ref().is_some_and(|recording| at < recording.started) => {}
        Action::Tap(..) | Action::Finish => {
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
                work_on(app, shared, job, take, true);
            }
        }
    }
}

fn start(app: &AppHandle, shared: &Arc<Shared>, purpose: Purpose) -> Option<Recording> {
    let settings = app.state::<AppState>().settings();
    // Typed, one that is still in line would take the place of the text selected now.
    if purpose == Purpose::Rewrite && shared.find(Take::will_be_typed).is_some() {
        log::info!("rewrite not started: a dictation is still to be typed");
        shared.update(|line| line.say(Message::plain(Step::StillTyping), Vec::new()));
        return None;
    }
    let subject = match purpose {
        Purpose::Dictate => None,
        Purpose::Rewrite => match rewrite::subject(&settings, app.state::<AppState>().practice()) {
            Ok(subject) => Some(subject),
            Err(message) => {
                log::info!("rewrite not started: {:?}, {:?}", message.step, message.why.cause);
                shared.update(|line| line.say(message, Vec::new()));
                return None;
            }
        },
    };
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
    shared.update(|line| line.start_recording(subject.is_some()));
    let quiet = settings.mute_while_speaking.then(quiet::begin);
    // a correction being watched for would now see this dictation's text too
    crate::learning::stop();
    let state = app.state::<AppState>();
    let capture = Capture::begin(&settings, &state.dictionary().texts(), subject);
    if settings.save_history {
        state.slow_apps().keep(platform::focus::slow_apps());
    }
    Some(Recording { started, recorder, capture, _quiet: quiet })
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
    work_on(app, shared, job, take, false);
}

/// Cancels a recording. One long enough to miss stays at hand while the capsule offers Undo.
fn discard(shared: &Arc<Shared>, recording: Recording) {
    if recording.started.elapsed() < WORTH_KEEPING {
        recording.recorder.cancel();
        return shared.update(|line| line.stop_recording());
    }
    let take = Take::new(recording.recorder.finish(), recording.capture);
    take.at_end(); // noted now, for an Undo later
    shared.update(|line| {
        line.stop_recording();
        line.say(Message::cancelled(), vec![Arc::new(take)]);
    });
}

/// Turns `take` into text on a thread of its own. `insists`: the user asked for it again.
fn work_on(app: &AppHandle, shared: &Arc<Shared>, job: u64, take: Arc<Take>, insists: bool) {
    let work = {
        let (app, shared, take) = (app.clone(), Arc::clone(shared), Arc::clone(&take));
        move || pipeline::run(&app, &shared, job, &take, insists)
    };
    if let Err(error) = thread::Builder::new().name("dictation".into()).spawn(work) {
        log::error!("no thread for a dictation: {error}");
        pipeline::fail(app, shared, job, &take);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::settings::Settings;

    #[test]
    fn work_that_panics_ends_there_and_nothing_else_does() {
        assert_eq!(unless_it_panics("a sum", || 1 + 1), Some(2));
        // without the message a panic prints
        assert_eq!(unless_it_panics("a sum", || panic::resume_unwind(Box::new("private words"))), None::<i32>);
    }

    #[test]
    fn only_a_dictation_goes_over_what_is_selected() {
        let item = serde_json::from_value(serde_json::json!({
            "id": "a", "at": 1, "text": "", "seconds": 1.0, "failed": { "cause": "network", "detail": "" },
        }));
        let audio = speech::Audio::new(vec![0.5; 16_000]);
        let mut take = Take::from_history(&item.unwrap(), audio, &Settings::default(), &[]);
        assert!(!take.will_be_typed(), "one retried from History is only shown there");
        take.is_typed = true;
        assert!(take.will_be_typed());
        take.capture.subject = Some(rewrite::Subject::Practice("text".into()));
        assert!(!take.will_be_typed(), "a rewrite checks what is selected first");
    }
}
