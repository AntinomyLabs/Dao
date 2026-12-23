//! The check on the model's output. The cleanup deletes freely (fillers, stutters, abandoned wording), so the
//! edit-distance limit does not apply. What it must not do is add words never spoken, answer the
//! dictation, leave most of it out, or drop a known term. A name filled in from the screen text
//! is the one kind of addition allowed.

use std::ops::Range;

use super::additions::{Additions, has_added_line};
use super::said::{Said, TAKING_BACK};
use super::units::{Unit, located_units};
use super::{Rejection, answers, kept};
use crate::text::{differences, occurrences};

/// An answer of up to this many units is short: two words in a row that replace nothing are then
/// an addition, although they are few.
const SHORT: usize = 12;

/// The longest texts compared unit by unit; the work grows with the product of the two.
const MOST_COMPARED: usize = 600;

pub(super) fn rejection(
    original: &str,
    corrected: &str,
    protected_terms: &[&str],
    screen_text: &str,
) -> Option<Rejection> {
    let said = Said::new(original);
    let written = located_units(corrected);
    if answers::opens_as_reply(&said, corrected, &written) {
        return Some(Rejection::Answered);
    }
    // A quarter more than was said, with room for a few fixed words in short input.
    if written.len() > (said.units.len() * 5).div_ceil(4).max(8) {
        return Some(Rejection::TooLong);
    }
    // Recognition fixes (配森 -> Python) bring in a few new units; whole new sentences bring more
    // than 30 %.
    let additions = Additions::find(&said, corrected, &written, screen_text);
    if additions.count() * 10 > (written.len() * 3).max(20) || has_added_line(&said, corrected) {
        return Some(Rejection::AddedContent);
    }
    let changes = changes(&said, &written);
    // A fix takes the place of what was heard; these words are simply more.
    let is_more =
        |(lost, new): &(Range<usize>, Range<usize>)| lost.is_empty() && additions.within(new).any(|run| run.len() > 1);
    if written.len() <= SHORT && changes.iter().any(is_more) {
        return Some(Rejection::AddedContent);
    }
    if answers::answers_question(&said, corrected, &written, &additions, &changes) {
        return Some(Rejection::Answered);
    }
    if kept::is_mostly_left_out(&said, corrected, &written, additions.has_filled_in_name) {
        return Some(Rejection::LeftOut);
    }
    if !protected_terms.is_empty() {
        let (original, corrected) = (original.to_lowercase(), corrected.to_lowercase());
        let is_lost = |term: &str| !has_term(&corrected, term) && !is_taken_back(&original, term);
        if protected_terms.iter().any(|term| is_lost(&term.to_lowercase())) {
            return Some(Rejection::DroppedTerm);
        }
    }
    None
}

/// The parts of `said.meant` and what `written` has in their place.
fn changes(said: &Said, written: &[Unit]) -> Vec<(Range<usize>, Range<usize>)> {
    if said.meant.len() > MOST_COMPARED || written.len() > MOST_COMPARED {
        return Vec::new();
    }
    let meant: Vec<&str> = said.meant.iter().map(String::as_str).collect();
    let written: Vec<&str> = written.iter().map(|unit| unit.text.as_ref()).collect();
    differences(&meant, &written)
}

/// `term` is a word of its own in `text`, or several of it ("APIs"); "ai" is not in "wait". Both
/// in lowercase.
pub(super) fn has_term(text: &str, term: &str) -> bool {
    occurrences(text, term).next().is_some() || occurrences(text, &format!("{term}s")).next().is_some()
}

/// How far after the word it is taken back, in characters.
const RIGHT_AFTER: usize = 12;

/// The speaker replaced `term` in the same breath: "用 Redis 不对用 Postgres". Leaving it out is
/// what the cleanup is for. Both in lowercase.
fn is_taken_back(original: &str, term: &str) -> bool {
    occurrences(original, term).any(|at| {
        let after: String = original[at + term.len()..].chars().take(RIGHT_AFTER).collect();
        let after = after.replace(',', "");
        TAKING_BACK.iter().any(|cue| after.contains(cue))
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_opener_the_user_said_is_not_an_answer() {
        let check = |said: &str, cleaned: &str| rejection(said, cleaned, &[], "");
        assert_eq!(check("嗯，好的，我们明天下午开会。", "好的，我们明天下午开会。"), None);
        assert_eq!(check("呃，没问题，我下午发给你。", "没问题，我下午发给你。"), None);
        assert_eq!(check("好的我们明天下午开会", "好的，我们明天下午开会。"), None);
        assert_eq!(check("um sure let's ship it tomorrow", "Sure, let's ship it tomorrow."), None);
        assert_eq!(check("帮我写一封请假邮件", "好的，以下是请假邮件"), Some(Rejection::Answered));
    }

    #[test]
    fn a_term_may_go_when_the_speaker_took_it_back() {
        let check = |said: &str, cleaned: &str| rejection(said, cleaned, &["Redis", "Postgres"], "");
        assert_eq!(check("用 Redis 不对用 Postgres 做缓存", "用 Postgres 做缓存。"), None);
        assert_eq!(check("use Redis no wait use Postgres for this", "Use Postgres for this."), None);
        assert_eq!(check("用 Redis 和 Postgres 做缓存", "用 Postgres 做缓存。"), Some(Rejection::DroppedTerm));
    }
}
