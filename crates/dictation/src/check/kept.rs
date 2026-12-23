//! How much of what was said an answer keeps. Fillers, stutters and wording that was taken back
//! may go, but a sentence that answers the dictation or sums it up keeps next to nothing.

use std::collections::HashSet;

use super::said::Said;
use super::units::{Unit, is_cjk_unit};

/// The least share of the different units of what was said, in percent, that an answer keeps.
const LEAST_KEPT: usize = 25;

/// How many different units go when the speaker takes something back: about a sentence.
const TAKEN_BACK: usize = 15;

/// Fewer different units than this say too little to judge by.
const ENOUGH: usize = 3;

/// The most units that may all end up in one number ("二十五パーセント" -> "25%").
const MOST_IN_A_NUMBER: usize = 6;

/// Whether `written`, the units of `corrected`, leave out more of `said` than a cleanup does.
/// `has_filled_in_name`: the screen gave the answer a name in place of its description.
pub(super) fn is_mostly_left_out(said: &Said, corrected: &str, written: &[Unit], has_filled_in_name: bool) -> bool {
    let content = said.content();
    if content.len() < ENOUGH {
        return false;
    }
    let answer: HashSet<&str> = written.iter().map(|unit| unit.text.as_ref()).collect();
    let lost: HashSet<&str> = content.difference(&answer).copied().collect();
    let kept = content.len() - lost.len();
    let respelled = respelled(said, corrected, written, &lost).min(lost.len());
    if kept == 0 {
        // Nothing but new words. That is a number, or names the recognizer wrote as it heard them.
        return if has_filled_in_name {
            !said.asks() && !said.describes()
        } else if corrected.contains(|c: char| c.is_ascii_digit()) && written.len() <= 2 {
            said.asks() || content.len() > MOST_IN_A_NUMBER
        } else {
            said.asks() || respelled * 2 < content.len()
        };
    }
    let taken_back = TAKEN_BACK * (said.times_taken_back() + usize::from(has_filled_in_name));
    (kept + respelled) * 100 < content.len().saturating_sub(taken_back) * LEAST_KEPT
}

/// How many of the `lost` units the new words may have been heard as. A Chinese syllable is about
/// two letters of a name (克劳德 -> Claude) and one of an abbreviation (诶皮爱 -> API); of an English
/// one it takes about four ("type script" -> TypeScript). A Han character has two kana or so. New
/// words in lowercase are no names, and count for nothing.
fn respelled(said: &Said, corrected: &str, written: &[Unit], lost: &HashSet<&str>) -> usize {
    let is_cjk = |unit: &str| unit.chars().all(is_cjk_unit);
    let heard_as_cjk = lost.iter().any(|unit| is_cjk(unit));
    let heard_as_kana = lost.iter().any(|unit| unit.chars().all(|c| matches!(c, '\u{3040}'..='\u{30FF}')));
    let syllables = |unit: &Unit| {
        let raw = &corrected[unit.range.clone()];
        let letters = raw.chars().count();
        if is_cjk(raw) {
            2 * usize::from(heard_as_kana)
        } else if !raw.contains(char::is_uppercase) {
            0
        } else if letters > 1 && raw.bytes().all(|b| b.is_ascii_uppercase()) {
            letters
        } else if heard_as_cjk {
            letters.div_ceil(2)
        } else {
            letters / 4
        }
    };
    let spoken = said.spoken();
    written.iter().filter(|unit| !spoken.contains(unit.text.as_ref())).map(syllables).sum()
}
