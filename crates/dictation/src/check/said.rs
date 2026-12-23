//! What was said, as the checks look at it: which words of it only fill a pause, and what it
//! asks. The lists need not be complete. A filler they miss counts as one word more that the
//! answer left out.

use std::borrow::Cow;
use std::collections::HashSet;

use super::units::{contains_han, spoken_units};
use crate::text::straight_apostrophes;

/// Taken out wherever they stand, in lowercase, the longer ones first.
const FILLER_PHRASES: &[&str] = &[
    "那个什么",
    "怎么说呢",
    "我想想",
    "就是说",
    "那个",
    "这个",
    "就是",
    "然后",
    "嗯",
    "呃",
    "额",
    "啊",
    "哦",
    "诶",
    "えーと",
    "えっと",
    "you know",
];

/// Taken out as whole words.
const FILLER_WORDS: &[&str] = &[
    "um",
    "uh",
    "er",
    "erm",
    "ah",
    "hmm",
    "mm",
    "like",
    "so",
    "well",
    "just",
    "basically",
    "actually",
    "okay",
    "ok",
    "right",
];

/// Words an answer may turn into digits, as units.
const NUMBER_CHARACTERS: &str = "零〇一二两三四五六七八九十百千万亿半点分之第号年月日时秒块元";
const NUMBER_WORDS: &str = "zero one two three four five six seven eight nine ten eleven twelve thirteen \
    fourteen fifteen sixteen seventeen eighteen nineteen twenty thirty forty fifty sixty seventy eighty ninety \
    hundred thousand million billion percent point half quarter o'clock dollars cents";
/// The ones of [`NUMBER_CHARACTERS`] that are digits themselves.
const DIGIT_CHARACTERS: &str = "零〇一二两三四五六七八九十百千万亿半";

/// What a question asks with, in Chinese, Japanese and Korean, where it stands in place of the
/// answer; and in English.
const ASKING: &[&str] = &[
    "什么时候",
    "什么地方",
    "什么",
    "多少",
    "多久",
    "怎么",
    "哪",
    "谁",
    "几",
    "何",
    "誰",
    "だれ",
    "どこ",
    "いつ",
    "いくら",
    "いくつ",
    "뭐",
    "무엇",
    "어디",
    "누구",
    "언제",
    "얼마",
    "몇",
];
const ASKING_WORDS: &[&str] = &["what", "who", "whom", "whose", "where", "when", "which", "why", "how"];

/// Said of something the speaker cannot recall the name of.
const DESCRIBING: &[&str] = &["那个", "这个", "叫", "called", "name", "thing"];

/// What follows one of [`ASKING_WORDS`] at the start of a question, but not in "what I want is".
const ASKING_NEXT: &[&str] = &[
    "is", "are", "was", "were", "am", "do", "does", "did", "can", "could", "will", "would", "should", "has", "have",
    "many", "much", "long", "far", "old", "time",
];

/// Said right after a word that was a slip of the tongue.
pub(super) const TAKING_BACK: &[&str] = &[
    "不对",
    "不是",
    "错了",
    "说错",
    "不，",
    "啊不",
    "哦不",
    "应该是",
    "no wait",
    "wait no",
    "i mean",
    "sorry",
    "scratch that",
];
/// Said to drop the whole sentence and start again.
const STARTING_AGAIN: &[&str] =
    &["算了", "不用了", "重新说", "重说", "重来", "我是说", "我的意思是", "never mind", "forget it", "actually no"];

/// Asked for in so many words, a line break is no surprise.
const BREAKS: &[&str] = &[
    "\n",
    "换行",
    "換行",
    "另起一",
    "新的一行",
    "下一行",
    "空一行",
    "新段落",
    "改行",
    "new line",
    "newline",
    "next line",
    "line break",
    "new paragraph",
];

pub(super) struct Said<'a> {
    pub units: Vec<Cow<'a, str>>,
    /// In lowercase, with straight apostrophes.
    pub lower: String,
    /// The units of `lower` without the fillers, in order.
    pub meant: Vec<String>,
}

impl<'a> Said<'a> {
    pub fn new(text: &'a str) -> Self {
        let lower = straight_apostrophes(text).to_lowercase();
        let unfilled = FILLER_PHRASES.iter().fold(lower.clone(), |text, phrase| text.replace(phrase, " "));
        let is_filler = |unit: &str| FILLER_WORDS.contains(&unit);
        let meant = spoken_units(&unfilled).into_iter().filter(|unit| !is_filler(unit)).map(Cow::into_owned).collect();
        Self { units: spoken_units(text), lower, meant }
    }

    /// Every unit that was said.
    pub fn spoken(&self) -> HashSet<&str> {
        self.units.iter().map(AsRef::as_ref).collect()
    }

    /// The different units an answer should still have: no fillers, and nothing that digits say
    /// as well.
    pub fn content(&self) -> HashSet<&str> {
        self.meant.iter().map(String::as_str).filter(|unit| !is_number(unit)).collect()
    }

    /// How often the speaker took something back.
    pub fn times_taken_back(&self) -> usize {
        let text = self.lower.replace(',', "");
        TAKING_BACK.iter().chain(STARTING_AGAIN).map(|cue| text.matches(cue).count()).sum()
    }

    pub fn asks_for_breaks(&self) -> bool {
        BREAKS.iter().any(|phrase| self.lower.contains(phrase))
    }

    /// There is a question word in it.
    pub fn asks(&self) -> bool {
        asking_word(&self.meant.concat()).is_some() || self.meant.iter().any(|unit| asks_in_english(unit))
    }

    /// It says that something has a name, or points at it without one.
    pub fn describes(&self) -> bool {
        DESCRIBING.iter().any(|word| self.lower.contains(word))
    }

    /// It starts as a question does in English.
    pub fn is_english_question(&self) -> bool {
        match self.meant.as_slice() {
            [first, next, ..] => {
                asks_in_english(first) && (first.contains('\'') || ASKING_NEXT.contains(&next.as_str()))
            }
            _ => false,
        }
    }

    /// It asks the listener to do something: "can you …", "你能…".
    pub fn is_request(&self) -> bool {
        let start = self.meant.iter().take(3).map(String::as_str).collect::<Vec<_>>();
        matches!(
            start.as_slice(),
            ["can" | "could" | "will" | "would", "you", ..]
                | ["你", "能" | "会", ..]
                | ["你", "可", ..]
                | ["能" | "可", "不", ..]
        )
    }
}

/// "What", and "what's" too.
pub(super) fn asks_in_english(unit: &str) -> bool {
    ASKING_WORDS.contains(&unit.split('\'').next().unwrap_or_default())
}

/// The question word in `text`, if it has one. Not for English.
pub(super) fn asking_word(text: &str) -> Option<&'static str> {
    ASKING.iter().find(|word| text.contains(*word)).copied()
}

/// Digits in an answer may stand for something in `text`.
pub(super) fn has_spoken_digits(text: &str) -> bool {
    text.contains(|c| DIGIT_CHARACTERS.contains(c))
}

fn is_number(unit: &str) -> bool {
    NUMBER_WORDS.split(' ').any(|word| word == unit) || (contains_han(unit) && NUMBER_CHARACTERS.contains(unit))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fillers_and_numbers_are_not_content() {
        let content = |text: &str| {
            let mut content: Vec<_> = Said::new(text).content().into_iter().map(str::to_owned).collect();
            content.sort_unstable();
            content.concat()
        };
        assert_eq!(content("嗯那个就是我我觉得百分之八十"), "得我觉");
        assert_eq!(content("um you know Twenty five percent of users"), "ofusers");
    }

    #[test]
    fn questions_and_requests_are_known_by_how_they_start() {
        assert!(Said::new("um what is the capital of France").is_english_question());
        assert!(Said::new("what’s the capital of France").is_english_question());
        assert!(!Said::new("what I want is a day off").is_english_question());
        assert!(Said::new("so could you check the build").is_request());
        assert!(Said::new("嗯你能帮我看一下吗").is_request());
        assert!(!Said::new("我能帮你看一下").is_request());
    }

    #[test]
    fn a_filler_with_a_question_word_in_it_asks_nothing() {
        assert!(Said::new("那个文件在哪里").asks());
        assert!(!Said::new("用那个什么配森写").asks());
        assert!(!Said::new("怎么说呢不太行").asks());
    }
}
