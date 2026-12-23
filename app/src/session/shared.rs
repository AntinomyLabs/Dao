//! Where the dictations stand, as every thread of the session sees it, and showing it: the
//! capsule, the main window and the tray hear of a change from here and nowhere else.

use std::sync::{Arc, Condvar, Mutex, MutexGuard};
use std::thread;
use std::time::Duration;

use tauri::AppHandle;

use super::line::{Line, View};
use super::message::Message;
use super::take::Take;
use super::unless_it_panics;
use crate::events::{self, DictationState, Phase};
use crate::stores::HistoryItem;
use crate::{tray, windows};

pub(super) struct Shared {
    app: AppHandle,
    line: Mutex<Line<Take>>,
    /// Told of every change, for those waiting their turn.
    changed: Condvar,
    /// What the windows were last told.
    shown: Mutex<View>,
}

impl Shared {
    pub fn new(app: AppHandle) -> Self {
        let line = Line::default();
        let shown = Mutex::new(line.view());
        Self { app, line: Mutex::new(line), changed: Condvar::new(), shown }
    }

    pub fn state(&self) -> DictationState {
        self.line().view().state
    }

    pub fn holds(&self, job: u64) -> bool {
        self.line().holds(job)
    }

    pub fn is_typing(&self, job: u64) -> bool {
        self.line().is_typing(job)
    }

    /// See [`Line::find`].
    pub fn find(&self, is_it: impl Fn(&Take) -> bool) -> Option<u64> {
        self.line().find(is_it)
    }

    /// Changes how things stand, and shows it.
    pub fn update<R>(self: &Arc<Self>, change: impl FnOnce(&mut Line<Take>) -> R) -> R {
        let result = change(&mut self.line());
        self.changed.notify_all();
        self.show();
        result
    }

    /// Ends the job with what there is to say about it. False if it was cancelled meanwhile.
    pub fn end(self: &Arc<Self>, job: u64, message: Option<Message>, takes: Vec<Arc<Take>>) -> bool {
        self.update(|line| {
            let held = line.holds(job);
            line.leave(job);
            if let Some(message) = message.filter(|_| held) {
                line.say(message, takes);
            }
            held
        })
    }

    /// Waits until everything spoken before `job` is done. False if it was cancelled meanwhile.
    pub fn wait_turn(&self, job: u64) -> bool {
        self.wait_until(|line| line.is_first(job) || !line.holds(job)).holds(job)
    }

    /// Waits for `job`'s turn to type its text, after which it can no longer be cancelled; `None`
    /// if it was cancelled before. Says whether another dictation was under way meanwhile. `text`
    /// is what History gets if the app quits before the job is done.
    pub fn begin_typing(self: &Arc<Self>, job: u64, text: Option<HistoryItem>) -> Option<bool> {
        let mut line = self.wait_until(|line| line.is_first(job) || !line.holds(job));
        let overlaps = line.holds(job).then(|| line.overlaps(job));
        line.begin_typing(job, text);
        drop(line);
        self.show();
        overlaps
    }

    /// See [`Line::unfinished`] and [`Line::texts_being_typed`]. Shows nothing, so it can be
    /// called while the app quits.
    pub fn unfinished(&self) -> (Vec<Arc<Take>>, Vec<HistoryItem>) {
        let line = self.line();
        (line.unfinished(), line.texts_being_typed())
    }

    /// Waits until `job` is done or cancelled.
    pub fn wait_done(&self, job: u64) {
        drop(self.wait_until(|line| !line.holds(job)));
    }

    fn wait_until(&self, reached: impl Fn(&Line<Take>) -> bool) -> MutexGuard<'_, Line<Take>> {
        self.changed.wait_while(self.line(), |line| !reached(line)).unwrap_or_else(|poisoned| poisoned.into_inner())
    }

    fn line(&self) -> MutexGuard<'_, Line<Take>> {
        self.line.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
    }

    /// Tells the windows how things stand, if that is news. An error on the way there must not take
    /// a dictation with it.
    fn show(self: &Arc<Self>) {
        unless_it_panics("showing how things stand", || self.show_news());
    }

    fn show_news(self: &Arc<Self>) {
        // Held to the end, so that the windows hear of two changes in the order they happened.
        let mut shown = self.shown.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
        let view = self.line().view();
        if view == *shown {
            return;
        }
        let is_recording = view.state.phase == Phase::Recording;
        let was_recording = shown.state.phase == Phase::Recording;
        let (has_capsule, had_capsule) = (has_capsule(&view.state), has_capsule(&shown.state));
        if (is_recording && !was_recording) || (has_capsule && !had_capsule) {
            windows::show_capsule(&self.app); // on the screen the pointer is on now
        }
        events::state(&self.app, &view.state);
        if !has_capsule && had_capsule {
            windows::hide_capsule(&self.app);
        }
        if is_recording != was_recording {
            tray::show_recording(&self.app, is_recording);
        }
        if let (Some(number), Some(message)) = (view.message, &view.state.message)
            && view.message != shown.message
        {
            self.expire(number, message.lasts());
        }
        *shown = view;
    }

    /// Ends message `number` after a while, unless something else ended it before.
    fn expire(self: &Arc<Self>, number: u64, after: Duration) {
        let shared = Arc::clone(self);
        thread::spawn(move || {
            thread::sleep(after);
            shared.update(|line| line.expire(number));
        });
    }
}

/// The capsule goes away while the text is typed: it never has focus, but gone it is not in a
/// screenshot or in the way of a focus change the paste may cause.
fn has_capsule(state: &DictationState) -> bool {
    state.message.is_some() || !matches!(state.phase, Phase::Idle | Phase::Inserting)
}
