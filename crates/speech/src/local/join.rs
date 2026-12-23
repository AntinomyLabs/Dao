//! Puts texts that were spoken one after the other into one: the turns MOSS writes, and the pieces
//! of a recording that was too long for a model.

/// With a space in between, but for Chinese and Japanese, which have none.
pub fn join<T: AsRef<str>>(texts: impl IntoIterator<Item = T>) -> String {
    let mut joined = String::new();
    for text in texts {
        let text = text.as_ref().trim();
        if let (Some(before), Some(after)) = (joined.chars().next_back(), text.chars().next()) {
            if !is_unspaced(before) || !is_unspaced(after) {
                joined.push(' ');
            } else if !is_punctuation(before) && !is_punctuation(after) {
                // There was a pause, and models often leave the comma out there.
                joined.push('，');
            }
        }
        joined.push_str(text);
    }
    joined
}

/// Chinese and Japanese characters and their punctuation, which take no spaces around them.
fn is_unspaced(c: char) -> bool {
    is_punctuation(c)
        || matches!(c, '\u{3000}'..='\u{30ff}' | '\u{3400}'..='\u{4dbf}' | '\u{4e00}'..='\u{9fff}' | '\u{ff00}'..='\u{ff65}')
}

/// Quotes, dashes and dots are written alike in English, where the other side asks for the space.
fn is_punctuation(c: char) -> bool {
    matches!(c, '\u{3001}'..='\u{3003}' | '\u{3008}'..='\u{3011}' | '\u{ff01}'..='\u{ff0f}' | '\u{ff1a}'..='\u{ff20}' | '\u{ff61}'..='\u{ff65}')
        || matches!(c, '\u{2014}' | '\u{2018}'..='\u{201d}' | '\u{2026}')
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn languages_with_spaces_get_one() {
        assert_eq!(join(["Hello.", " How are you? "]), "Hello. How are you?");
        assert_eq!(join(["He said “hi.”", "Then he left."]), "He said “hi.” Then he left.");
        assert_eq!(join(["", "Hello.", ""]), "Hello.");
        assert_eq!(join::<&str>([]), "");
    }

    #[test]
    fn chinese_gets_a_comma_only_where_nothing_stands() {
        assert_eq!(join(["已经改好了", "并且加上了监控"]), "已经改好了，并且加上了监控");
        assert_eq!(join(["已经改好了。", "并且加上了监控"]), "已经改好了。并且加上了监控");
        assert_eq!(join(["他说“好”", "然后走了"]), "他说“好”然后走了");
    }
}
