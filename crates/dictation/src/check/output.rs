//! Cleans boring wrappers off the model's answer before it is checked.

use super::thinking::without_thinking;
use crate::text::starts_with_ignoring_ascii_case;

/// Labels some models put before the text even when told not to.
const LABELS: &[&str] = &["Corrected text:", "Corrected:", "Output:", "Result:", "修正后：", "修正结果：", "结果："];

/// Quote pairs a whole answer is sometimes wrapped in.
const QUOTES: &[(char, char)] = &[('"', '"'), ('“', '”'), ('\'', '\''), ('‘', '’')];

/// The model's answer without the thinking before it, a leading label, a code fence, the
/// transcript tags, or quotes around it, unless `said`, the transcript, starts with the same label
/// or mark itself. Only such wrappers are removed; whether the text is safe to insert is for
/// [`super::rejection_reason`] to decide.
pub fn normalize_model_output(output: &str, said: &str) -> String {
    let said = said.trim();
    let mut value = without_thinking(output, said);
    let label = LABELS.iter().find(|label| starts_with_ignoring_ascii_case(value, label));
    if let Some(label) =
        label.filter(|label| !starts_with_ignoring_ascii_case(said, label.trim_end_matches([':', '：'])))
    {
        value = value[label.len()..].trim();
    }
    let unfenced;
    if value.starts_with("```") && value.ends_with("```") {
        unfenced = inside_fence(value).replace("```", "");
        value = unfenced.trim();
    }
    if let Some(inner) = value.strip_prefix("<transcript>").and_then(|rest| rest.strip_suffix("</transcript>")) {
        value = inner.trim();
    }
    if let (Some(first), Some(last)) = (value.chars().next(), value.chars().next_back())
        && QUOTES.contains(&(first, last))
        && !said.starts_with(first)
    {
        // A lone quote mark leaves nothing.
        let inner = value.get(first.len_utf8()..value.len() - last.len_utf8()).unwrap_or("");
        // “登录”改成“登入” is not one quote but two.
        if !inner.contains([first, last]) {
            value = inner.trim();
        }
    }
    value.to_owned()
}

/// The text in a fence, without what the first line says about it, such as "markdown".
fn inside_fence(fenced: &str) -> &str {
    let inside = fenced.trim_matches('`');
    match inside.split_once('\n') {
        // Some models put the text itself on that line.
        Some((label, text)) if label.trim_end().bytes().all(|b| b.is_ascii_graphic()) => text,
        Some(_) => inside,
        None => inside.strip_prefix("text ").unwrap_or(inside),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wrappers_are_removed() {
        assert_eq!(normalize_model_output("Corrected text: “我在写 Python 和 JSON”", ""), "我在写 Python 和 JSON");
        assert_eq!(normalize_model_output("output: done", ""), "done");
        assert_eq!(normalize_model_output("修正结果：你好", ""), "你好");
        assert_eq!(normalize_model_output("```text\nhello\n```", ""), "hello");
        assert_eq!(normalize_model_output("  'quoted'  ", ""), "quoted");
        assert_eq!(normalize_model_output("\"", ""), "");
        assert_eq!(normalize_model_output("<transcript>你好。</transcript>", ""), "你好。");
    }

    #[test]
    fn the_whole_first_line_of_a_fence_goes() {
        for output in [
            "```markdown\n1. 牛奶\n2. 面包\n```",
            "```\n1. 牛奶\n2. 面包\n```",
            "```txt \r\n1. 牛奶\n2. 面包\n```",
            "````md\n1. 牛奶\n2. 面包\n````",
        ] {
            assert_eq!(normalize_model_output(output, "第一牛奶第二面包"), "1. 牛奶\n2. 面包", "{output}");
        }
        assert_eq!(normalize_model_output("```text hello```", ""), "hello");
        assert_eq!(normalize_model_output("```明天开会\n后天休息```", ""), "明天开会\n后天休息");
        assert_eq!(normalize_model_output("```let us meet\ntomorrow```", ""), "let us meet\ntomorrow");
        assert_eq!(normalize_model_output("```", ""), "");
    }

    #[test]
    fn the_thinking_before_the_answer_goes() {
        let output = "<think>\nThe user said: 你好\n</think>\n\nOutput: 你好。";
        assert_eq!(normalize_model_output(output, "嗯你好"), "你好。");
        assert_eq!(normalize_model_output("<think>The user", "嗯你好"), "");
    }

    #[test]
    fn text_that_only_looks_wrapped_inside_is_kept() {
        assert_eq!(normalize_model_output("He said \"hi\" to me", ""), "He said \"hi\" to me");
        assert_eq!(normalize_model_output("Results: 3 passed", ""), "Results: 3 passed");
    }

    #[test]
    fn what_the_user_said_is_not_a_wrapper() {
        assert_eq!(normalize_model_output("“登录”改成“登入”", "登录改成登入"), "“登录”改成“登入”");
        assert_eq!(normalize_model_output("结果：测试全部通过了。", "结果测试全部通过了"), "结果：测试全部通过了。");
        assert_eq!(
            normalize_model_output("Output: nothing was written.", "output nothing was written"),
            "Output: nothing was written."
        );
        assert_eq!(normalize_model_output("结果：你好。", "嗯你好"), "你好。");
    }
}
