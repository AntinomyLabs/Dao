//! Telling a reply to the dictation from the dictation itself.

use std::ops::Range;

use super::additions::Additions;
use super::said::{Said, asking_word, asks_in_english, has_spoken_digits};
use super::units::{Unit, is_cjk_unit};
use crate::text::{opens_with, straight_apostrophes};

/// Openers of a reply rather than a cleaned dictation.
const ANSWER_PREFIXES: &[&str] = &[
    "sure",
    "certainly",
    "of course",
    "here is",
    "here's",
    "as an ai",
    "好的，",
    "好的,",
    "当然",
    "以下是",
    "没问题",
    "是的，",
    "是的,",
    "可以，",
    "可以,",
];

/// Yes and no, and what else they may have been said as.
const YES_OR_NO: &[(&str, &[&str])] =
    &[("yes", &["yes", "yeah", "yep", "yup", "ya"]), ("no", &["no", "nope", "nah", "know"])];

/// How somebody who was asked to do something starts to answer.
const FIRST_PERSON: &[&str] = &["i", "i'll", "i'm", "i've", "i'd", "我"];

/// `corrected` starts as a reply does, and the speaker did not say that themselves.
pub(super) fn opens_as_reply(said: &Said, corrected: &str, written: &[Unit]) -> bool {
    // "嗯，好的，我们明天开会" starts with 好的 once its filler is gone: the user said it.
    let start = straight_apostrophes(corrected);
    if ANSWER_PREFIXES
        .iter()
        .any(|prefix| opens_with(&start, prefix) && !letters(&said.lower).contains(&letters(prefix)))
    {
        return true;
    }
    let Some(first) = written.first() else {
        return false;
    };
    let spoken = said.spoken();
    // "Yes, I can", but "No problem" may be a slip of the recognizer.
    let is_set_off = corrected[first.range.end..].starts_with([',', '.', '!', '，', '。', '！']);
    let says_yes_or_no = YES_OR_NO
        .iter()
        .any(|(word, said_as)| first.text == *word && is_set_off && !said_as.iter().any(|word| spoken.contains(word)));
    let answers_for_itself = said.is_request()
        && FIRST_PERSON.contains(&first.text.as_ref())
        && !spoken.contains(first.text.as_ref())
        && said.times_taken_back() == 0;
    says_yes_or_no || answers_for_itself
}

/// `corrected` has the answer where the question was: "法国的首都是巴黎" for "法国的首都是哪里".
/// `changes` are the parts of `said.meant` and what `written` has in their place.
pub(super) fn answers_question(
    said: &Said,
    corrected: &str,
    written: &[Unit],
    additions: &Additions,
    changes: &[(Range<usize>, Range<usize>)],
) -> bool {
    let has_digits = |text: &str| text.contains(|c: char| c.is_ascii_digit());
    let said_digits = has_digits(&said.lower);
    // In English the words move, so the question word is nowhere to be found.
    let is_question = |unit: &Unit| asks_in_english(&unit.text);
    if said.is_english_question() && !corrected.contains(['?', '？']) && !written.iter().any(is_question) {
        return additions.count() > 0 || (has_digits(corrected) && !said_digits);
    }
    changes.iter().any(|(lost, new)| {
        let lost = said.meant[lost.clone()].concat();
        let Some(word) = asking_word(&lost) else {
            return false;
        };
        // Something else was in its place too, so the new words may be that: "用什么配森写".
        if lost.chars().filter(|c| !word.contains(*c) && !"里儿个位天些年的".contains(*c)).count() > 1 {
            return false;
        }
        // One character for another is a homophone: 谁 for 水, 哪里 for 那里.
        let is_answer = |run: Range<usize>| run.len() > 1 || !written[run.start].text.chars().all(is_cjk_unit);
        let from = new.start.checked_sub(1).map_or(0, |before| written[before].range.end);
        let to = written.get(new.end).map_or(corrected.len(), |after| after.range.start);
        let is_number = has_digits(&corrected[from..to]) && !said_digits && !has_spoken_digits(&lost);
        additions.within(new).any(is_answer) || is_number
    })
}

/// Letters and digits only, in lowercase: recognition may leave out the commas.
fn letters(text: &str) -> String {
    text.chars().filter(|c| c.is_alphanumeric()).flat_map(char::to_lowercase).collect()
}
