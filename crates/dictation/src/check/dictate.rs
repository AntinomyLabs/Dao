//! The check on the model's output. The cleanup deletes freely (fillers, stutters, abandoned wording), so the
//! edit-distance limit does not apply. What it must not do is add: words never spoken, an answer
//! to the dictation, or a rewrite that drops a known term. A name filled in from the screen text
//! is the one kind of addition allowed.

use std::borrow::Cow;
use std::collections::HashSet;

use super::Rejection;
use super::units::spoken_units;
use crate::text::starts_with_ignoring_ascii_case;

/// Openers of a reply rather than a cleaned dictation.
const ANSWER_PREFIXES: &[&str] =
    &["sure", "certainly", "of course", "here is", "here's", "as an ai", "好的，", "好的,", "当然", "以下是", "没问题"];

/// The longest name, in units, that may be filled in from the screen text.
const FILLED_IN_NAME_LIMIT: usize = 12;

pub(super) fn rejection(
    original: &str,
    corrected: &str,
    protected_terms: &[&str],
    screen_text: &str,
) -> Option<Rejection> {
    let answer = ANSWER_PREFIXES.iter().find(|prefix| starts_with_ignoring_ascii_case(corrected, prefix));
    if let Some(prefix) = answer
        && !starts_with_ignoring_ascii_case(original, prefix)
    {
        return Some(Rejection::Answered);
    }
    let original_units = spoken_units(original);
    let corrected_units = spoken_units(corrected);
    // A quarter more than was said, with room for a few fixed words in short input.
    if corrected_units.len() > (original_units.len() * 5).div_ceil(4).max(8) {
        return Some(Rejection::TooLong);
    }
    // Recognition fixes (配森 -> Python) bring in a few new units; whole new sentences bring more
    // than 30 %.
    let spoken: HashSet<&str> = original_units.iter().map(|unit| unit.as_ref()).collect();
    let added = added_unit_count(&corrected_units, &spoken, &spoken_units(screen_text));
    if added * 10 > (corrected_units.len() * 3).max(20) {
        return Some(Rejection::AddedContent);
    }
    if !protected_terms.is_empty() {
        let corrected = corrected.to_lowercase();
        if protected_terms.iter().any(|term| !corrected.contains(&term.to_lowercase())) {
            return Some(Rejection::DroppedTerm);
        }
    }
    None
}

/// Units of `corrected` that were never spoken, leaving out a short run that appears word for
/// word in the screen text: a name the speaker could not recall ("那个叫什么来着" -> Qdrant).
fn added_unit_count(corrected: &[Cow<str>], spoken: &HashSet<&str>, screen: &[Cow<str>]) -> usize {
    corrected
        .split(|unit| spoken.contains(unit.as_ref()))
        .filter(|run| !is_filled_in_name(run, screen))
        .map(<[_]>::len)
        .sum()
}

fn is_filled_in_name(run: &[Cow<str>], screen: &[Cow<str>]) -> bool {
    !run.is_empty() && run.len() <= FILLED_IN_NAME_LIMIT && screen.windows(run.len()).any(|window| window == run)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn added(corrected: &str, spoken: &str, screen: &str) -> usize {
        let said = spoken_units(spoken);
        let said: HashSet<&str> = said.iter().map(|unit| unit.as_ref()).collect();
        added_unit_count(&spoken_units(corrected), &said, &spoken_units(screen))
    }

    #[test]
    fn only_short_runs_copied_word_for_word_from_the_screen_are_left_out() {
        assert_eq!(added("跟王建国说一声", "跟那个谁说一声", "王建国：预算明天给你"), 0);
        // Not word for word on screen.
        assert_eq!(added("跟王国建说一声", "跟那个谁说一声", "王建国：预算明天给你"), 3);
        // Longer than a name, even if it is on screen.
        let sentence = "预算明天上午十点之前发到你的邮箱里";
        assert_eq!(added(sentence, "", &format!("王建国：{sentence}")), spoken_units(sentence).len());
        assert_eq!(added("add Qdrant to the deps", "add that vector thing to the deps", "We picked Qdrant."), 0);
    }
}
