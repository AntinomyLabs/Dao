//! Learning from the user's own corrections. After a dictation is inserted, the app reads the
//! field around the cursor for a while; when the user has replaced a misheard word with the
//! right one ("polerceco" → "PostgreSQL"), the pair is offered for the dictionary. Once taken,
//! [`crate::vocabulary::replace_heard`] writes the right word whenever the same one is heard.
//!
//! Only replacements that look like vocabulary count: a term or name, not a rewritten
//! sentence, not a fixed typo in an ordinary word.

mod diff;

use crate::text::{first_chars, last_chars};

/// How much text on each side identifies where the dictation went.
const ANCHOR_CHARS: usize = 16;
/// The longest side of a pair, in characters; longer is a rewrite, not a word.
const PAIR_CHARS: usize = 40;
/// The most Latin words on a side of a pair.
const PAIR_WORDS: usize = 4;
/// At most this many separate replacements in one dictation; more is editing, not correcting.
const MOST_PAIRS: usize = 3;

/// A misheard word and what the user wrote instead.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Correction {
    pub heard: String,
    pub written: String,
}

/// Where a dictation went in its field: the text just before and just after it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Insertion {
    inserted: String,
    prefix: String,
    suffix: String,
}

impl Insertion {
    /// Finds `inserted` just before the cursor, as it is right after the paste. `before` and
    /// `after` are the field's text on either side of the cursor.
    pub fn find(before: &str, after: &str, inserted: &str) -> Option<Self> {
        let inserted = inserted.trim();
        let before = before.trim_end();
        if inserted.is_empty() || !before.ends_with(inserted) {
            return None;
        }
        let prefix = last_chars(&before[..before.len() - inserted.len()], ANCHOR_CHARS);
        Some(Self {
            inserted: inserted.to_owned(),
            prefix: prefix.to_owned(),
            suffix: first_chars(after, ANCHOR_CHARS).to_owned(),
        })
    }

    pub fn inserted(&self) -> &str {
        &self.inserted
    }

    /// The dictation as it reads now, between the same neighbours; `None` when they cannot
    /// be found (the user edited them, or the cursor moved far away).
    pub fn edited(&self, before: &str, after: &str) -> Option<String> {
        let view = format!("{before}{after}");
        let start = match self.prefix.is_empty() {
            true => 0,
            false => view.find(&self.prefix)? + self.prefix.len(),
        };
        let end = match self.suffix.is_empty() {
            true => view.len(),
            false => start + view[start..].find(&self.suffix)?,
        };
        let region = view[start..end].trim();
        let plausible = region.chars().count() <= self.inserted.chars().count() * 2 + 64;
        plausible.then(|| region.to_owned())
    }
}

/// The replacements in `edited` that look like the user correcting a misheard word.
/// `is_known_word` says whether a lowercase word is correctly spelled English: replacing one
/// ("their" → "there") is grammar, and would be wrong to repeat everywhere.
pub fn corrections(inserted: &str, edited: &str, is_known_word: impl Fn(&str) -> bool) -> Vec<Correction> {
    let Some(hunks) = diff::replacements(inserted, edited) else {
        return Vec::new();
    };
    let last = hunks.len().saturating_sub(1);
    let pairs: Vec<Correction> = hunks
        .into_iter()
        .enumerate()
        // at the very end, a longer word is usually the user typing on
        .filter(|(index, hunk)| !(*index == last && hunk.at_end && hunk.written.starts_with(&hunk.heard)))
        .map(|(_, hunk)| Correction { heard: hunk.heard, written: hunk.written })
        .filter(|pair| looks_like_vocabulary(pair, &is_known_word))
        .collect();
    if pairs.len() > MOST_PAIRS { Vec::new() } else { pairs }
}

fn looks_like_vocabulary(pair: &Correction, is_known_word: &impl Fn(&str) -> bool) -> bool {
    let (heard, written) = (pair.heard.as_str(), pair.written.as_str());
    let short = |text: &str| text.chars().count() <= PAIR_CHARS && latin_words(text).count() <= PAIR_WORDS;
    if heard == written || !short(heard) || !short(written) {
        return false;
    }
    // a term ("PostgreSQL", "Python"), or a name of two or more characters ("王小明")
    let is_term = written.chars().any(|c| c.is_ascii_alphabetic());
    let is_name = [heard, written].iter().all(|side| side.chars().count() >= 2 && side.chars().all(is_cjk));
    if !is_term && !is_name {
        return false;
    }
    // spelling the same word differently ("postgre sql" → "PostgreSQL") is always welcome
    if squeezed(heard) == squeezed(written) {
        return true;
    }
    let heard_words: Vec<&str> = latin_words(heard).collect();
    let all_real_words = !heard_words.is_empty()
        && heard.chars().all(|c| !is_cjk(c))
        && heard_words.iter().all(|word| is_known_word(&word.to_lowercase()));
    !all_real_words
}

fn latin_words(text: &str) -> impl Iterator<Item = &str> {
    text.split(|c: char| !c.is_ascii_alphanumeric()).filter(|word| word.chars().any(|c| c.is_ascii_alphabetic()))
}

/// Lowercase, without spaces or punctuation.
fn squeezed(text: &str) -> String {
    text.chars().filter(|c| c.is_alphanumeric()).flat_map(char::to_lowercase).collect()
}

/// Chinese, Japanese or Korean script.
pub(crate) fn is_cjk(c: char) -> bool {
    matches!(c,
        '\u{3040}'..='\u{30ff}' // kana
        | '\u{3400}'..='\u{4dbf}' | '\u{4e00}'..='\u{9fff}' | '\u{f900}'..='\u{faff}' // Han
        | '\u{ac00}'..='\u{d7af}' // Hangul
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn found(inserted: &str, edited: &str) -> Vec<(String, String)> {
        let english = ["their", "there", "radios", "post", "the"];
        corrections(inserted, edited, |word| english.contains(&word))
            .into_iter()
            .map(|pair| (pair.heard, pair.written))
            .collect()
    }

    fn pair(heard: &str, written: &str) -> Vec<(String, String)> {
        vec![(heard.to_owned(), written.to_owned())]
    }

    #[test]
    fn a_replaced_term_is_found() {
        assert_eq!(found("我想用 polerceco 建表", "我想用 PostgreSQL 建表"), pair("polerceco", "PostgreSQL"));
        assert_eq!(found("我想用配森解析杰森文件", "我想用 Python 解析杰森文件"), pair("配森", "Python"));
        assert_eq!(found("记得把 postar SQL 带上。", "记得把 PostgreSQL 带上。"), pair("postar SQL", "PostgreSQL"));
        assert_eq!(found("Ask 王晓明 tomorrow", "Ask 王小明 tomorrow"), Vec::new(), "one character apart: a typo");
        assert_eq!(found("找张伟明聊聊", "找章维民聊聊"), pair("张伟明", "章维民"));
    }

    #[test]
    fn several_terms_in_one_dictation() {
        assert_eq!(
            found("用 polerceco 和 red is 做缓存", "用 PostgreSQL 和 Redis 做缓存"),
            vec![("polerceco".into(), "PostgreSQL".into()), ("red is".into(), "Redis".into())]
        );
    }

    #[test]
    fn grammar_typing_on_and_rewrites_are_not_vocabulary() {
        assert_eq!(found("I put it their", "I put it there"), Vec::new(), "both are English words");
        assert_eq!(
            found("Use radios for caching", "Use Redis for caching"),
            Vec::new(),
            "a real word, risky to replace"
        );
        assert_eq!(found("我想用 Postgre", "我想用 PostgreSQL 建一张用户表"), Vec::new(), "typing on");
        assert_eq!(found("我们明天开会", "我们后天开会"), Vec::new(), "not a term or name");
        assert_eq!(
            found("so the plan is to ship it on monday", "We will release the new version next week, after review"),
            Vec::new()
        );
        assert_eq!(found("看看 polerceco", "看看 polerceco"), Vec::new());
    }

    #[test]
    fn the_dictation_is_found_between_its_neighbours() {
        let insertion = Insertion::find("Notes: 我想用 polerceco 建表", "", "我想用 polerceco 建表").unwrap();
        assert!(Insertion::find("Notes: ", "", "something else").is_none());
        // the user fixed the word and moved the cursor into the middle
        assert_eq!(insertion.edited("Notes: 我想用 Postgre", "SQL 建表").as_deref(), Some("我想用 PostgreSQL 建表"));

        let insertion =
            Insertion::find("前面的文字 我想用 polerceco 建表 ", "\n后面一行", "我想用 polerceco 建表").unwrap();
        assert_eq!(
            insertion.edited("前面的文字 我想用 PostgreSQL 建表 \n", "后面一行").as_deref(),
            Some("我想用 PostgreSQL 建表")
        );
        assert_eq!(insertion.edited("完全不一样的地方", ""), None);
    }
}
