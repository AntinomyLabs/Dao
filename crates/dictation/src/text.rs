//! Small text helpers shared by the modules of this crate. Lengths count characters (Unicode
//! scalar values), not bytes.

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

/// Whether `text` contains `part`, ignoring the case of ASCII letters.
pub(crate) fn contains_ignoring_ascii_case(text: &str, part: &str) -> bool {
    part.is_empty() || text.as_bytes().windows(part.len()).any(|window| window.eq_ignore_ascii_case(part.as_bytes()))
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
        assert!(contains_ignoring_ascii_case("MY_API_KEY", "api_key"));
        assert!(!contains_ignoring_ascii_case("tok", "token"));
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
