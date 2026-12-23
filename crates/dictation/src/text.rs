//! Small text helpers shared by the modules of this crate. Lengths count characters (Unicode
//! scalar values), not bytes.

use std::borrow::Cow;
use std::ops::Range;

/// The first `count` characters of `text`, without copying.
pub(crate) fn first_chars(text: &str, count: usize) -> &str {
    match text.char_indices().nth(count) {
        Some((end, _)) => &text[..end],
        None => text,
    }
}

/// The last `count` characters of `text`, without copying.
pub(crate) fn last_chars(text: &str, count: usize) -> &str {
    if count == 0 {
        return "";
    }
    match text.char_indices().nth_back(count - 1) {
        Some((start, _)) => &text[start..],
        None => text,
    }
}

/// Whether `text` starts with `prefix`, ignoring the case of ASCII letters.
pub(crate) fn starts_with_ignoring_ascii_case(text: &str, prefix: &str) -> bool {
    text.as_bytes().get(..prefix.len()).is_some_and(|head| head.eq_ignore_ascii_case(prefix.as_bytes()))
}

/// Whether `text` starts with `prefix` as [`starts_with_ignoring_ascii_case`] does, and not with a
/// longer word: "Surely" does not open with "sure".
pub(crate) fn opens_with(text: &str, prefix: &str) -> bool {
    starts_with_ignoring_ascii_case(text, prefix) && stands_alone(text, &(0..prefix.len()))
}

/// `text` with ’ written as ': the same words, whichever apostrophe a model or a page uses.
pub(crate) fn straight_apostrophes(text: &str) -> Cow<'_, str> {
    if text.contains('’') { Cow::Owned(text.replace('’', "'")) } else { Cow::Borrowed(text) }
}

/// `range` is not the start or end of a longer Latin word.
pub(crate) fn stands_alone(text: &str, range: &Range<usize>) -> bool {
    let joins = |a: Option<char>, b: Option<char>| {
        a.zip(b).is_some_and(|(a, b)| a.is_ascii_alphanumeric() && b.is_ascii_alphanumeric())
    };
    let inside = &text[range.clone()];
    !joins(text[..range.start].chars().next_back(), inside.chars().next())
        && !joins(inside.chars().next_back(), text[range.end..].chars().next())
}

/// Where `term` stands in `text` as a word of its own. In Chinese it may touch other characters.
pub(crate) fn occurrences(text: &str, term: &str) -> impl Iterator<Item = usize> {
    text.match_indices(term).map(|(at, _)| at).filter(move |at| stands_alone(text, &(*at..at + term.len())))
}

/// Where `a` and `b` differ along their longest common subsequence, in order: the part of `a`
/// and what `b` has in its place, either of which may be empty. The work and the memory grow with
/// the product of the two lengths, so the caller keeps them short.
pub(crate) fn differences<T: PartialEq>(a: &[T], b: &[T]) -> Vec<(Range<usize>, Range<usize>)> {
    let common = common_lengths(a, b);
    let at = |i: usize, j: usize| i * (b.len() + 1) + j;
    let mut differences = Vec::new();
    let (mut i, mut j) = (0, 0);
    let (mut from_i, mut from_j) = (0, 0);
    loop {
        let done = i == a.len() && j == b.len();
        if done || (i < a.len() && j < b.len() && a[i] == b[j]) {
            if (from_i, from_j) != (i, j) {
                differences.push((from_i..i, from_j..j));
            }
            if done {
                return differences;
            }
            (i, j) = (i + 1, j + 1);
            (from_i, from_j) = (i, j);
        } else if j == b.len() || (i < a.len() && common[at(i + 1, j)] >= common[at(i, j + 1)]) {
            i += 1;
        } else {
            j += 1;
        }
    }
}

/// `table[i * (b.len() + 1) + j]`: the longest common subsequence of `a[i..]` and `b[j..]`.
fn common_lengths<T: PartialEq>(a: &[T], b: &[T]) -> Vec<u16> {
    let width = b.len() + 1;
    let mut table = vec![0u16; (a.len() + 1) * width];
    for i in (0..a.len()).rev() {
        for j in (0..b.len()).rev() {
            table[i * width + j] = if a[i] == b[j] {
                table[(i + 1) * width + j + 1] + 1
            } else {
                table[(i + 1) * width + j].max(table[i * width + j + 1])
            };
        }
    }
    table
}

/// Levenshtein distance: the fewest insertions, deletions and substitutions that turn `a` into
/// `b`. Takes characters for whole texts and bytes for ASCII words.
pub(crate) fn edit_distance<T: PartialEq>(a: &[T], b: &[T]) -> usize {
    let mut previous: Vec<usize> = (0..=b.len()).collect();
    let mut current = vec![0; b.len() + 1];
    for (i, x) in a.iter().enumerate() {
        current[0] = i + 1;
        for (j, y) in b.iter().enumerate() {
            let substitution = previous[j] + usize::from(x != y);
            current[j + 1] = substitution.min(previous[j + 1] + 1).min(current[j] + 1);
        }
        std::mem::swap(&mut previous, &mut current);
    }
    previous[b.len()]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn character_slices_count_characters_not_bytes() {
        assert_eq!(first_chars("配森abc", 3), "配森a");
        assert_eq!(first_chars("ab", 5), "ab");
        assert_eq!(last_chars("abc配森", 3), "c配森");
        assert_eq!(last_chars("ab", 5), "ab");
        assert_eq!(last_chars("ab", 0), "");
    }

    #[test]
    fn ascii_case_is_ignored_and_other_text_must_match() {
        assert!(starts_with_ignoring_ascii_case("Sure, here", "sure"));
        assert!(starts_with_ignoring_ascii_case("好的，以下是", "好的，"));
        assert!(!starts_with_ignoring_ascii_case("su", "sure"));
    }

    #[test]
    fn a_word_stands_alone_between_anything_but_latin_letters() {
        assert!(stands_alone("用AI写", &(3..5)));
        assert!(stands_alone("an ai.", &(3..5)));
        assert!(!stands_alone("wait", &(1..3)));
        assert!(opens_with("Sure, here", "sure"));
        assert!(!opens_with("Surely here", "sure"));
    }

    #[test]
    fn differences_come_in_pairs() {
        let words = |text: &'static str| text.split(' ').collect::<Vec<_>>();
        let (said, written) = (words("can you check it"), words("yes i can check that"));
        assert_eq!(differences(&said, &written), [(0..0, 0..2), (1..2, 3..3), (3..4, 4..5)]);
        assert_eq!(differences(&said, &said), []);
    }

    #[test]
    fn edit_distance_counts_single_edits() {
        assert_eq!(edit_distance(b"redis", b"readios"), 2);
        assert_eq!(edit_distance(b"", b"abc"), 3);
        assert_eq!(edit_distance(b"abc", b""), 3);
        let a: Vec<char> = "请打开设置页面".chars().collect();
        let b: Vec<char> = "明天去买咖啡豆".chars().collect();
        assert_eq!(edit_distance(&a, &b), 7);
    }
}
