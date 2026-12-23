//! The check on a rewrite. What the user asked for can be anything, so there is no telling from
//! the words whether the answer is right; the user sees it at once and can undo it. What is caught
//! here is an answer that is not the text itself.

use super::thinking::without_thinking;
use super::{Rejection, unfinished};
use crate::text::{opens_with, straight_apostrophes};

/// Openers of a line that introduces the text ("Here is the shorter version:").
const INTRODUCTIONS: &[&str] =
    &["sure", "certainly", "of course", "here is", "here's", "here are", "好的", "当然", "以下是", "没问题"];

/// `output` ready to take the place of `selected`, with the same blanks and line breaks around it.
/// The same as `selected` when the model saw nothing to change.
pub fn rewritten(selected: &str, output: &str, finish_reason: Option<&str>) -> Result<String, Rejection> {
    if let Some(rejection) = unfinished(finish_reason) {
        return Err(rejection);
    }
    let text = selected.trim();
    let mut output = without_thinking(output, selected);
    if let Some(inner) = output.strip_prefix("<selected_text>").and_then(|rest| rest.strip_suffix("</selected_text>")) {
        output = inner.trim();
    }
    if output.is_empty() {
        return Err(Rejection::Empty);
    }
    if is_introduced(output) && !is_introduced(text) {
        return Err(Rejection::Answered);
    }
    let start = selected.len() - selected.trim_start().len();
    let end = selected.trim_end().len();
    Ok([&selected[..start], output, &selected[end..]].concat())
}

/// The first line leads up to what follows it.
fn is_introduced(text: &str) -> bool {
    let first = text.lines().next().unwrap_or_default().trim_end();
    first.len() < text.len()
        && first.ends_with([':', '：'])
        && INTRODUCTIONS.iter().any(|opener| opens_with(&straight_apostrophes(first), opener))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_blanks_around_the_selection_stay() {
        assert_eq!(rewritten("  做不了。\n\n", "恐怕做不了。\n", None).unwrap(), "  恐怕做不了。\n\n");
        assert_eq!(rewritten("a\nb", "<selected_text>\nb\na\n</selected_text>", Some("stop")).unwrap(), "b\na");
    }

    #[test]
    fn marks_the_user_may_have_asked_for_stay() {
        for asked_for in ["“道”", "```rust\nlet x = 1;\n```", "以下是三点：速度、准确、隐私"] {
            assert_eq!(rewritten("x", asked_for, None).unwrap(), asked_for);
        }
    }

    #[test]
    fn an_answer_that_is_not_the_text_is_not_used() {
        assert_eq!(rewritten("x", "half of i", Some("length")), Err(Rejection::FinishLength));
        assert_eq!(rewritten("x", "half of i", Some("content_filter")), Err(Rejection::Unfinished));
        assert_eq!(rewritten("x", " \n", None), Err(Rejection::Empty));
        assert_eq!(rewritten("明天见", "好的，以下是改写后的文字：\n明日再会", None), Err(Rejection::Answered));
        assert_eq!(rewritten("See you", "Here's a politer version:\n\nSee you soon", None), Err(Rejection::Answered));
    }

    #[test]
    fn a_curly_apostrophe_introduces_as_well() {
        assert_eq!(rewritten("See you", "Here’s a politer version:\n\nSee you soon", None), Err(Rejection::Answered));
    }

    #[test]
    fn the_thinking_never_takes_the_place_of_the_selection() {
        let thought = "<think>\nThey want it politer.\n</think>\n\n";
        assert_eq!(rewritten("明天见\n", &format!("{thought}明日再会"), None).unwrap(), "明日再会\n");
        assert_eq!(rewritten("明天见", "They want it politer.\n</think>\n明日再会", None).unwrap(), "明日再会");
        let fenced = format!("{thought}<selected_text>\n明日再会\n</selected_text>");
        assert_eq!(rewritten("明天见", &fenced, Some("stop")).unwrap(), "明日再会");
        assert_eq!(rewritten("明天见", "<think>\nThey want it politer.", Some("stop")), Err(Rejection::Empty));
        // Text about such tags is changed like any other.
        assert_eq!(rewritten("<think>a</think> b", "<think>a</think> c", None).unwrap(), "<think>a</think> c");
    }

    #[test]
    fn an_introduction_that_was_selected_is_part_of_the_text() {
        let selected = "Here is the plan:\n- ship it";
        assert_eq!(rewritten(selected, "Here is our plan:\n- ship it", None).unwrap(), "Here is our plan:\n- ship it");
    }
}
