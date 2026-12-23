//! The thinking some models write before their answer. Services put it in a field of its own;
//! a server on this computer or in the local network may leave it in the text.

use std::sync::LazyLock;

use regex::Regex;

static TAG: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?i)</?think(?:ing)?\s*>").expect("valid pattern"));

/// `output` from where the answer starts. The opening tag may be missing, when it was the last
/// thing in the prompt. Empty when the thinking never ends, since no answer follows it. A `source`
/// with such tags is a text about them, and then those in `output` belong to it.
pub(super) fn without_thinking<'a>(output: &'a str, source: &str) -> &'a str {
    let mut rest = output.trim();
    if TAG.is_match(source) {
        return rest;
    }
    let closes = |tag: &regex::Match| tag.as_str().starts_with("</");
    while let Some(tag) = TAG.find(rest) {
        if !closes(&tag) && tag.start() > 0 {
            break;
        }
        match TAG.find_iter(rest).find(closes) {
            Some(end) => rest = rest[end.end()..].trim_start(),
            None => return "",
        }
    }
    rest
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_answer_after_the_thinking_is_left() {
        for output in [
            "<think>The user said 你好.</think>\n\n你好。",
            "<think>\n\n</think>\n\n你好。",
            "<Thinking>\nHm.\n</THINKING>你好。",
            "Okay, the user said 你好.\n</think>\n\n你好。",
            "<think>one</think> <think>two</think> 你好。",
            "  你好。\n",
        ] {
            assert_eq!(without_thinking(output, "你好"), "你好。", "{output}");
        }
    }

    #[test]
    fn thinking_without_an_end_leaves_no_answer() {
        assert_eq!(without_thinking("<think>The user wants 你好", "你好"), "");
        assert_eq!(without_thinking("<think>one</think><thinking>two", "你好"), "");
    }

    #[test]
    fn tags_that_are_part_of_the_text_stay() {
        let text = "<think>plan</think> comes first";
        assert_eq!(without_thinking(text, "<THINK>plan</think> comes 1st"), text);
        assert_eq!(without_thinking("Write <think>plan</think> first", ""), "Write <think>plan</think> first");
    }
}
