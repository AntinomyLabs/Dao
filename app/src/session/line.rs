//! Where every dictation stands. One may record while earlier ones are still being turned into
//! text; those stand in a line, and their texts go in one at a time in the order they were
//! spoken. Plain data without a window, a thread or a clock, so its rules are tested here.

use std::collections::VecDeque;
use std::sync::Arc;

use super::message::{Message, Step};
use crate::events::{DictationState, Phase};
use crate::stores::HistoryItem;

pub(super) struct Line<T> {
    recording: bool,
    /// That recording says what to do with the selected text.
    rewrites: bool,
    jobs: VecDeque<Job<T>>,
    last_number: u64,
    /// The number at which the last recording began.
    last_started: u64,
    /// The first is shown. One that offers to bring something back is never pushed aside for good:
    /// a message without a button is shown before it, and one with a button after it.
    notices: VecDeque<Notice<T>>,
}

/// A recording being turned into text.
struct Job<T> {
    number: u64,
    take: Arc<T>,
    phase: Phase,
    /// Others were in line with it, before or behind.
    had_company: bool,
    /// For History, once it is being typed.
    text: Option<HistoryItem>,
}

/// What the capsule says, and the recordings its button would bring back.
struct Notice<T> {
    /// A new one each time it is hidden. When its time is up it is ended by its number, so only
    /// the time on screen counts, and shown again it has all of it.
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
        self.hide_notices();
    }

    pub fn stop_recording(&mut self) {
        self.recording = false;
    }

    /// The recording under way, if any, is lost to an error in 道 itself. The user has to hear of
    /// it, or they would wait for their text.
    pub fn lose_recording(&mut self) {
        if std::mem::take(&mut self.recording) {
            self.say(Message::plain(Step::Recognition), Vec::new());
        }
    }

    /// Puts a recording at the end of the line; the number stands for it from then on.
    pub fn join(&mut self, take: Arc<T>) -> u64 {
        let number = self.next_number();
        let had_company = !self.jobs.is_empty();
        self.jobs.iter_mut().for_each(|job| job.had_company = true);
        self.jobs.push_back(Job { number, take, phase: Phase::Transcribing, had_company, text: None });
        number
    }

    /// The number of the first recording in line that `is_it` knows.
    pub fn find(&self, is_it: impl Fn(&T) -> bool) -> Option<u64> {
        self.jobs.iter().find(|job| is_it(&job.take)).map(|job| job.number)
    }

    /// Another dictation was under way at some time since `number` joined the line, so what has
    /// focus now may be meant for that one.
    pub fn overlaps(&self, number: u64) -> bool {
        self.last_started > number || self.jobs.iter().any(|job| job.number == number && job.had_company)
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

    /// From here on `number` cannot be cancelled. `text` is what History gets if the app quits
    /// before it is done, see [`texts_being_typed`](Self::texts_being_typed).
    pub fn begin_typing(&mut self, number: u64, text: Option<HistoryItem>) {
        if let Some(job) = self.jobs.iter_mut().find(|job| job.number == number) {
            (job.phase, job.text) = (Phase::Inserting, text);
        }
    }

    pub fn is_typing(&self, number: u64) -> bool {
        self.jobs.iter().any(|job| job.number == number && job.phase == Phase::Inserting)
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

    /// Says `message`; its button brings back `takes`. It replaces a message without a button. One
    /// that has a button makes way for a message without, which may be the answer to a key just
    /// pressed, and is shown again after it; another one with a button waits its turn.
    pub fn say(&mut self, message: Message, takes: Vec<Arc<T>>) {
        self.notices.retain(|notice| !notice.takes.is_empty());
        let is_brief = takes.is_empty();
        if is_brief {
            self.hide_notices();
        }
        let notice = Notice { number: self.next_number(), message, takes };
        if is_brief { self.notices.push_front(notice) } else { self.notices.push_back(notice) }
    }

    /// What was shown is not any more. If it is shown again, its time starts anew.
    fn hide_notices(&mut self) {
        for notice in &mut self.notices {
            self.last_number += 1;
            notice.number = self.last_number;
        }
    }

    /// The button was pressed: the recordings to do again. That message is over. One without a
    /// button may have come before it in the same moment.
    pub fn take_back(&mut self) -> Vec<Arc<T>> {
        let pressed = self.notices.iter().position(|notice| !notice.takes.is_empty());
        pressed.and_then(|index| self.notices.remove(index)).map_or_else(Vec::new, |notice| notice.takes)
    }

    /// The recordings `same` knows are being done again from elsewhere: no message offers them now.
    pub fn stop_offering(&mut self, same: impl Fn(&T) -> bool) {
        self.notices.retain(|notice| !notice.takes.iter().any(|take| same(take)));
    }

    /// The time of message `number` is up. Its recordings go with it. A number from before it was
    /// hidden ends nothing.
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

    /// The texts on their way into a field, for when the app quits before they are in History.
    pub fn texts_being_typed(&self) -> Vec<HistoryItem> {
        self.jobs.iter().filter_map(|job| job.text.clone()).collect()
    }

    fn next_number(&mut self) -> u64 {
        self.last_number += 1;
        self.last_number
    }
}

#[cfg(test)]
mod tests {
    use super::super::message::Button;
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
    fn a_message_with_a_button_is_only_pushed_aside_for_a_moment() {
        let mut line = line();
        line.say(Message::cancelled(), vec![Arc::new(Name("cancelled"))]);
        line.say(Message::plain(Step::NothingSelected), Vec::new());
        assert_eq!(said(&line), Some(Step::NothingSelected), "a key was pressed, and this is why nothing came of it");
        line.expire(line.view().message.unwrap());
        assert_eq!(said(&line), Some(Step::Cancelled), "back again");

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
    fn a_button_does_what_it_said_even_if_another_message_came_first() {
        let mut line = line();
        line.say(Message::cancelled(), vec![Arc::new(Name("cancelled"))]);
        line.say(Message::plain(Step::Copied), Vec::new());
        assert_eq!(names(line.take_back()), ["cancelled"], "pressed in the moment the other one came");
        assert_eq!(said(&line), Some(Step::Copied));
    }

    #[test]
    fn only_the_time_on_screen_counts() {
        let mut line = line();
        line.say(failed(), vec![Arc::new(Name("unsaved"))]);
        let hide = [
            |line: &mut Line<Name>| {
                line.start_recording(false);
                line.stop_recording();
            },
            |line: &mut Line<Name>| {
                line.say(Message::plain(Step::Copied), Vec::new());
                line.expire(line.view().message.unwrap());
            },
        ];
        for hide in hide {
            let before = line.view().message.unwrap();
            hide(&mut line);
            // the timer of the time before runs out
            line.expire(before);
            assert_eq!(said(&line), Some(Step::Recognition));
            assert_ne!(line.view().message, Some(before), "so its time starts anew");
        }
        line.expire(line.view().message.unwrap());
        assert_eq!(said(&line), None);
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
    fn recordings_brought_back_together_overlap() {
        let mut line = line();
        for name in ["first", "second"] {
            line.join(Arc::new(Name(name)));
        }
        let takes = line.cancel();
        line.say(Message::cancelled(), takes);
        let jobs: Vec<u64> = line.take_back().into_iter().map(|take| line.join(take)).collect();
        assert!(jobs.iter().all(|&job| line.overlaps(job)), "each goes where it was spoken, the first too");
        line.leave(jobs[1]);
        assert!(line.overlaps(jobs[0]), "whatever became of the other");
    }

    #[test]
    fn a_recording_in_line_is_found_again() {
        let mut line = line();
        let job = line.join(Arc::new(Name("retried")));
        assert_eq!(line.find(|take| take.0 == "retried"), Some(job));
        line.leave(job);
        assert_eq!(line.find(|take| take.0 == "retried"), None);
    }

    #[test]
    fn a_recording_lost_to_an_error_is_not_lost_in_silence() {
        let mut line = line();
        line.start_recording(false);
        line.lose_recording();
        assert_eq!((line.phase(), said(&line)), (Phase::Idle, Some(Step::Recognition)));
        line.start_recording(false);
        line.stop_recording();
        line.lose_recording();
        assert_eq!(said(&line), None, "nothing was being recorded");
    }

    #[test]
    fn a_text_being_typed_is_kept_when_the_app_quits() {
        let item = HistoryItem {
            id: "typing".into(),
            at: 0,
            text: "text".into(),
            recognized: None,
            original: None,
            app: None,
            seconds: 1.0,
            failed: None,
        };
        let mut line = line();
        let typing = line.join(Arc::new(Name("typing")));
        line.join(Arc::new(Name("waiting")));
        assert!(line.texts_being_typed().is_empty() && !line.is_typing(typing));
        line.begin_typing(typing, Some(item.clone()));
        assert!(line.is_typing(typing));
        assert_eq!(line.texts_being_typed(), [item]);
        assert_eq!(names(line.unfinished()), ["waiting"], "as a text, not as a recording to try again");
        line.leave(typing);
        assert!(line.texts_being_typed().is_empty(), "it is in History by now");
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
