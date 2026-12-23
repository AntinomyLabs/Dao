//! MOSS writes who spoke and when into its text: `[0.42][S01]Hello.[1.10][1.30][S02]Hi.[2.05]`.
//! Only the words are wanted here. The engine takes the marks out as well, but leaves them all in
//! when the model forgets a speaker, and puts a space between turns, which Chinese does not have.

use super::join::join;

/// The words of the model's own output, without the marks.
pub fn plain_text(raw: &str) -> String {
    join(turns(raw))
}

/// What stands between the marks, trimmed, without empty pieces.
fn turns(raw: &str) -> Vec<&str> {
    let mut turns = Vec::new();
    let mut start = 0;
    let mut at = 0;
    while let Some(open) = raw[at..].find('[').map(|found| at + found) {
        match mark_length(&raw[open..]) {
            Some(length) => {
                turns.push(&raw[start..open]);
                start = open + length;
                at = start;
            }
            None => at = open + 1,
        }
    }
    turns.push(&raw[start..]);
    turns.into_iter().map(str::trim).filter(|turn| !turn.is_empty()).collect()
}

/// The length of the time (`[12.34]`) or speaker (`[S01]`) that `text` starts with, if it does.
fn mark_length(text: &str) -> Option<usize> {
    let end = text.find(']')?;
    let inside = &text[1..end];
    let is_number = |part: &str| !part.is_empty() && part.bytes().all(|byte| byte.is_ascii_digit());
    let is_mark = match inside.strip_prefix('S') {
        Some(speaker) => is_number(speaker),
        None => inside.split_once('.').is_some_and(|(whole, rest)| is_number(whole) && is_number(rest)),
    };
    is_mark.then_some(end + 1)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_words_are_left() {
        assert_eq!(plain_text("[0.04][S01] Move the meeting.[4.96][5.10][S02] Yes.[5.60]"), "Move the meeting. Yes.");
        assert_eq!(plain_text("[0.00][S01][1.00]"), "");
        assert_eq!(plain_text(""), "");
    }

    #[test]
    fn marks_go_even_when_the_speaker_is_missing_or_the_end_is_cut_off() {
        assert_eq!(plain_text("[5.12]Can it be shipped tomorrow?[8.40]"), "Can it be shipped tomorrow?");
        assert_eq!(plain_text("[0.00][S01]好的，明天见"), "好的，明天见");
    }

    #[test]
    fn chinese_turns_join_with_a_comma_unless_there_is_punctuation() {
        assert_eq!(
            plain_text("[0.07][S01]我们已经改好了[13.76][13.84][S01]并且加上了报警。[21.14][21.24][S01]第二件事"),
            "我们已经改好了，并且加上了报警。第二件事"
        );
        assert_eq!(plain_text("[0.00][S01]用 Redis[1.00][1.20][S01]做缓存[2.00]"), "用 Redis 做缓存");
    }

    #[test]
    fn other_brackets_were_said() {
        assert_eq!(plain_text("[0.00][S01]see [note] and [1] here[1.00]"), "see [note] and [1] here");
        assert_eq!(plain_text("a [ b"), "a [ b");
    }
}
