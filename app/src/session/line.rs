//! Where every dictation stands. One may record while earlier ones are still being turned into
//! text; those stand in a line, and their texts go in one at a time in the order they were
//! spoken. Plain data without a window, a thread or a clock, so its rules are tested here.

use std::collections::VecDeque;
use std::sync::Arc;

use super::message::Message;
use crate::events::Phase;

pub(super) struct Line<T> {
    recording: bool,
    jobs: VecDeque<Job<T>>,
    last_number: u64,
    notice: Option<Notice<T>>,
}

/// A recording being turned into text.
struct Job<T> {
    number: u64,
    take: Arc<T>,
    phase: Phase,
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
    pub phase: Phase,
    /// With its number: the same words said twice are two messages.
    pub message: Option<(u64, Message)>,
}

impl<T> Default for Line<T> {
    fn default() -> Self {
        Self { recording: false, jobs: VecDeque::new(), last_number: 0, notice: None }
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
        let notice = self.notice.as_ref().filter(|_| !self.recording);
        View { phase: self.phase(), message: notice.map(|notice| (notice.number, notice.message.clone())) }
    }

    /// The user moved on: what the capsule said before is over.
    pub fn start_recording(&mut self) {
        self.recording = true;
        self.notice = None;
    }

    pub fn stop_recording(&mut self) {
        self.recording = false;
    }

    /// Puts a recording at the end of the line; the number stands for it from then on.
    pub fn join(&mut self, take: Arc<T>) -> u64 {
        let number = self.next_number();
        self.jobs.push_back(Job { number, take, phase: Phase::Transcribing });
        number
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

    /// Says `message`; its button brings back `takes`. Replaces what was said before.
    pub fn say(&mut self, message: Message, takes: Vec<Arc<T>>) {
        let number = self.next_number();
        self.notice = Some(Notice { number, message, takes });
    }

    /// The message's button was pressed: the recordings to do again. The message is over.
    pub fn take_back(&mut self) -> Vec<Arc<T>> {
        self.notice.take().map_or_else(Vec::new, |notice| notice.takes)
    }

    /// The time of message `number` is up. Its recordings go with it.
    pub fn expire(&mut self, number: u64) {
        if self.notice.as_ref().is_some_and(|notice| notice.number == number) {
            self.notice = None;
        }
    }

    fn next_number(&mut self) -> u64 {
        self.last_number += 1;
        self.last_number
    }
}

#[cfg(test)]
mod tests {
    use super::super::message::Step;
    use super::*;

    /// Stands for a recording.
    struct Name(&'static str);

    fn line() -> Line<Name> {
        Line::default()
    }

    fn said(line: &Line<Name>) -> Option<Step> {
        line.view().message.map(|(_, message)| message.step)
    }

    fn names(takes: Vec<Arc<Name>>) -> Vec<&'static str> {
        takes.iter().map(|take| take.0).collect()
    }

    #[test]
    fn the_next_one_may_record_while_the_last_is_worked_on() {
        let mut line = line();
        line.start_recording();
        assert_eq!(line.phase(), Phase::Recording);
        line.stop_recording();
        let first = line.join(Arc::new(Name("first")));
        assert_eq!(line.phase(), Phase::Transcribing);

        line.start_recording();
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
        line.start_recording();
        line.say(Message::plain(Step::NoSpeech), Vec::new());
        assert_eq!(said(&line), None);
        line.stop_recording();
        assert_eq!(said(&line), Some(Step::NoSpeech));
        line.start_recording();
        line.stop_recording();
        assert_eq!(said(&line), None, "speaking again ends it");
    }

    #[test]
    fn an_old_message_running_out_does_not_end_a_newer_one() {
        let mut line = line();
        line.say(Message::plain(Step::NoSpeech), Vec::new());
        let (old, _) = line.view().message.unwrap();
        line.say(Message::plain(Step::NoSpeech), vec![Arc::new(Name("kept"))]);
        assert_ne!(line.view().message.unwrap().0, old, "the same words again are a new message");
        line.expire(old);
        assert_eq!(said(&line), Some(Step::NoSpeech));
        assert_eq!(names(line.take_back()), ["kept"]);
    }
}
