//! Where every dictation stands. One may record while earlier ones are still being turned into
//! text; those stand in a line, and their texts go in one at a time in the order they were
//! spoken. Plain data without a window, a thread or a clock, so its rules are tested here.

use std::collections::VecDeque;
use std::sync::Arc;

use super::message::Message;
use crate::events::{DictationState, Phase};

pub(super) struct Line<T> {
    recording: bool,
    /// That recording says what to do with the selected text.
    rewrites: bool,
    jobs: VecDeque<Job<T>>,
    last_number: u64,
    /// The number at which the last recording began.
    last_started: u64,
    /// The first is shown. One that offers to bring something back is never pushed aside: what
    /// comes after it waits.
    notices: VecDeque<Notice<T>>,
}

/// A recording being turned into text.
struct Job<T> {
    number: u64,
    take: Arc<T>,
    phase: Phase,
    /// Others were in line before it.
    is_behind: bool,
}

/// What the capsule says, and the recordings its button would bring back.
struct Notice<T> {
    number: u64,
    message: Message,
    takes: Vec<Arc<T>>,
}

/// What the windows show. Two of these differ when there is something new to show.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct View {
    pub state: DictationState,
    /// The message's number: the same words said twice are two messages.
    pub message: Option<u64>,
}

impl<T> Default for Line<T> {
    fn default() -> Self {
        Self {
            recording: false,
            rewrites: false,
            jobs: VecDeque::new(),
            last_number: 0,
            last_started: 0,
            notices: VecDeque::new(),
        }
    }
}

impl<T> Line<T> {
    /// Recording comes first, since it is what the user is doing; then the oldest in line.
    pub fn phase(&self) -> Phase {
        match self.jobs.front() {
            _ if self.recording => Phase::Recording,
            Some(job) => job.phase,
            None => Phase::Idle,
        }
    }

    /// A message waits while the user speaks, and is shown over the work of those in line.
    pub fn view(&self) -> View {
        let notice = self.notices.front().filter(|_| !self.recording);
        let state = DictationState {
            phase: self.phase(),
            rewrites: self.recording && self.rewrites,
            message: notice.map(|notice| notice.message.clone()),
        };
        View { state, message: notice.map(|notice| notice.number) }
    }

    /// The user moved on: what the capsule said before is over, but for a failed recording that
    /// is kept nowhere else.
    pub fn start_recording(&mut self, rewrites: bool) {
        self.recording = true;
        self.rewrites = rewrites;
        self.last_started = self.next_number();
        self.notices.retain(|notice| notice.message.is_last_chance());
    }

    pub fn stop_recording(&mut self) {
        self.recording = false;
    }

    /// Puts a recording at the end of the line; the number stands for it from then on.
    pub fn join(&mut self, take: Arc<T>) -> u64 {
        let number = self.next_number();
        let is_behind = !self.jobs.is_empty();
        self.jobs.push_back(Job { number, take, phase: Phase::Transcribing, is_behind });
        number
    }

    /// Another dictation was under way at some time since `number` was spoken, so what has focus
    /// now may be meant for that one.
    pub fn overlaps(&self, number: u64) -> bool {
        self.last_started > number || self.jobs.iter().any(|job| job.number == number && job.is_behind)
    }

    /// Still in line: neither done nor cancelled.
    pub fn holds(&self, number: u64) -> bool {
        self.jobs.iter().any(|job| job.number == number)
    }

    pub fn is_first(&self, number: u64) -> bool {
        self.jobs.front().is_some_and(|job| job.number == number)
    }

    pub fn set_phase(&mut self, number: u64, phase: Phase) {
        if let Some(job) = self.jobs.iter_mut().find(|job| job.number == number) {
            job.phase = phase;
        }
    }

    pub fn leave(&mut self, number: u64) {
        self.jobs.retain(|job| job.number != number);
    }

    /// Takes everyone out of the line whose text is not being typed at this moment.
    pub fn cancel(&mut self) -> Vec<Arc<T>> {
        let (typing, cancelled) = self.jobs.drain(..).partition(|job| job.phase == Phase::Inserting);
        self.jobs = typing;
        cancelled.into_iter().map(|job: Job<T>| job.take).collect()
    }

    /// Says `message`; its button brings back `takes`. Replaces a message without a button, and
    /// waits behind one that has it.
    pub fn say(&mut self, message: Message, takes: Vec<Arc<T>>) {
        let number = self.next_number();
        self.notices.retain(|notice| !notice.takes.is_empty());
        self.notices.push_back(Notice { number, message, takes });
    }

    /// The button of the message shown was pressed: the recordings to do again. The message is over.
    pub fn take_back(&mut self) -> Vec<Arc<T>> {
        self.notices.pop_front().map_or_else(Vec::new, |notice| notice.takes)
    }

    /// The recordings `same` knows are being done again from elsewhere: no message offers them now.
    pub fn stop_offering(&mut self, same: impl Fn(&T) -> bool) {
        self.notices.retain(|notice| !notice.takes.iter().any(|take| same(take)));
    }

    /// The time of message `number` is up. Its recordings go with it.
    pub fn expire(&mut self, number: u64) {
        self.notices.retain(|notice| notice.number != number);
    }

    /// Everything whose text is nowhere yet, for when the app quits: those in line, and failed
    /// ones that are kept nowhere else. Not what the user cancelled.
    pub fn unfinished(&self) -> Vec<Arc<T>> {
        let waiting = self.jobs.iter().filter(|job| job.phase != Phase::Inserting).map(|job| &job.take);
        let failed = self.notices.iter().filter(|notice| notice.message.is_last_chance()).flat_map(|n| &n.takes);
        waiting.chain(failed).cloned().collect()
    }

    fn next_number(&mut self) -> u64 {
        self.last_number += 1;
        self.last_number
    }
}

#[cfg(test)]
mod tests {
    use super::super::message::{Button, Step};
    use super::*;

    /// Stands for a recording.
    struct Name(&'static str);

    fn line() -> Line<Name> {
        Line::default()
    }

    fn said(line: &Line<Name>) -> Option<Step> {
        line.view().state.message.map(|message| message.step)
    }

    fn names(takes: Vec<Arc<Name>>) -> Vec<&'static str> {
        takes.iter().map(|take| take.0).collect()
    }

    #[test]
    fn the_next_one_may_record_while_the_last_is_worked_on() {
        let mut line = line();
        line.start_recording(false);
        assert_eq!(line.phase(), Phase::Recording);
        line.stop_recording();
        let first = line.join(Arc::new(Name("first")));
        assert_eq!(line.phase(), Phase::Transcribing);

        line.start_recording(false);
        line.set_phase(first, Phase::Polishing);
        assert_eq!(line.phase(), Phase::Recording, "what the user is doing comes first");
        line.stop_recording();
        let second = line.join(Arc::new(Name("second")));
        assert_eq!(line.phase(), Phase::Polishing);

        // the second is ready sooner, and still waits
        assert!(line.is_first(first) && !line.is_first(second));
        line.leave(first);
        assert!(line.is_first(second));
        line.leave(second);
        assert_eq!(line.phase(), Phase::Idle);
    }

    #[test]
    fn cancelling_empties_the_line_and_undo_brings_all_of_it_back() {
        let mut line = line();
        let first = line.join(Arc::new(Name("first")));
        line.join(Arc::new(Name("second")));
        let takes = line.cancel();
        line.say(Message::cancelled(), takes);
        assert!(!line.holds(first));
        assert_eq!((line.phase(), said(&line)), (Phase::Idle, Some(Step::Cancelled)));

        assert_eq!(names(line.take_back()), ["first", "second"]);
        assert_eq!(said(&line), None);
        assert!(line.take_back().is_empty(), "the button works once");
    }

    #[test]
    fn the_capsule_knows_what_is_being_recorded() {
        let mut line = line();
        line.start_recording(true);
        assert!(line.view().state.rewrites);
        line.stop_recording();
        assert!(!line.view().state.rewrites, "from here on the phase says it");
        line.start_recording(false);
        assert!(!line.view().state.rewrites);
    }

    #[test]
    fn a_text_being_typed_cannot_be_cancelled_any_more() {
        let mut line = line();
        let typing = line.join(Arc::new(Name("typing")));
        line.join(Arc::new(Name("next")));
        line.set_phase(typing, Phase::Inserting);
        assert_eq!(names(line.cancel()), ["next"], "undoing it would type it twice");
        assert!(line.holds(typing));
    }

    #[test]
    fn a_message_waits_until_the_user_stops_speaking() {
        let mut line = line();
        line.start_recording(false);
        line.say(Message::plain(Step::NoSpeech), Vec::new());
        assert_eq!(said(&line), None);
        line.stop_recording();
        assert_eq!(said(&line), Some(Step::NoSpeech));
        line.start_recording(false);
        line.stop_recording();
        assert_eq!(said(&line), None, "speaking again ends it");
    }

    fn failed() -> Message {
        Message::plain(Step::Recognition).with(Button::Retry)
    }

    #[test]
    fn a_message_with_a_button_is_not_pushed_aside() {
        let mut line = line();
        line.say(Message::cancelled(), vec![Arc::new(Name("cancelled"))]);
        line.say(Message::plain(Step::Copied), Vec::new());
        line.say(failed(), vec![Arc::new(Name("failed"))]);
        assert_eq!(said(&line), Some(Step::Cancelled));
        assert_eq!(names(line.take_back()), ["cancelled"], "the button does what it said");
        // the plain one in between has given way to the newer one
        assert_eq!(said(&line), Some(Step::Recognition));
        line.stop_offering(|take| take.0 == "failed");
        assert_eq!(said(&line), None, "done again from History meanwhile");
    }

    #[test]
    fn a_failure_kept_nowhere_else_outlives_the_next_recording() {
        let mut line = line();
        line.say(failed(), vec![Arc::new(Name("unsaved"))]);
        line.say(Message { saved: true, ..failed() }, vec![Arc::new(Name("in History"))]);
        line.start_recording(false);
        line.stop_recording();
        assert_eq!(names(line.take_back()), ["unsaved"]);
        assert_eq!(said(&line), None);
    }

    #[test]
    fn dictations_overlap_when_one_begins_before_the_other_is_done() {
        let mut line = line();
        line.start_recording(false);
        line.stop_recording();
        let first = line.join(Arc::new(Name("first")));
        assert!(!line.overlaps(first));
        line.start_recording(false);
        assert!(line.overlaps(first), "the user may be elsewhere by now");
        line.stop_recording();
        let second = line.join(Arc::new(Name("second")));
        line.leave(first);
        assert!(line.overlaps(second), "typing the first may have brought its app to the front");
    }

    #[test]
    fn quitting_saves_what_has_no_text_yet() {
        let mut line = line();
        let typing = line.join(Arc::new(Name("typing")));
        line.set_phase(typing, Phase::Inserting);
        line.join(Arc::new(Name("waiting")));
        line.say(Message::cancelled(), vec![Arc::new(Name("cancelled"))]);
        line.say(failed(), vec![Arc::new(Name("failed"))]);
        assert_eq!(names(line.unfinished()), ["waiting", "failed"]);
    }

    #[test]
    fn an_old_message_running_out_does_not_end_a_newer_one() {
        let mut line = line();
        line.say(Message::plain(Step::NoSpeech), Vec::new());
        let old = line.view().message.unwrap();
        line.say(Message::plain(Step::NoSpeech), vec![Arc::new(Name("kept"))]);
        assert_ne!(line.view().message.unwrap(), old, "the same words again are a new message");
        line.expire(old);
        assert_eq!(said(&line), Some(Step::NoSpeech));
        assert_eq!(names(line.take_back()), ["kept"]);
    }
}
