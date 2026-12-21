//! Cleans boring wrappers off the model's answer before it is checked.

use crate::text::starts_with_ignoring_ascii_case;

/// Labels some models put before the text even when told not to.
const LABELS: &[&str] = &["Corrected text:", "Corrected:", "Output:", "Result:", "修正后：", "修正结果：", "结果："];

/// Quote pairs a whole answer is sometimes wrapped in.
const QUOTES: &[(char, char)] = &[('"', '"'), ('“', '”'), ('\'', '\''), ('‘', '’')];

/// The model's answer without a leading label, a code fence, the transcript tags, or quotes
/// around it.
/// Only such wrappers are removed; whether the text is safe to insert is for
/// [`super::rejection_reason`] to decide.
pub fn normalize_model_output(output: &str) -> String {
    let mut value = output.trim();
    if let Some(label) = LABELS.iter().find(|label| starts_with_ignoring_ascii_case(value, label)) {
        value = value[label.len()..].trim();
    }
    let unfenced;
    if value.starts_with("```") && value.ends_with("```") {
        unfenced = value.replace("```text", "").replace("```", "");
        value = unfenced.trim();
    }
    if let Some(inner) = value.strip_prefix("<transcript>").and_then(|rest| rest.strip_suffix("</transcript>")) {
        value = inner.trim();
    }
    if let (Some(first), Some(last)) = (value.chars().next(), value.chars().next_back())
        && QUOTES.contains(&(first, last))
    {
        // A lone quote mark leaves nothing.
        value = value.get(first.len_utf8()..value.len() - last.len_utf8()).unwrap_or("").trim();
    }
    value.to_owned()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wrappers_are_removed() {
        assert_eq!(normalize_model_output("Corrected text: “我在写 Python 和 JSON”"), "我在写 Python 和 JSON");
        assert_eq!(normalize_model_output("output: done"), "done");
        assert_eq!(normalize_model_output("修正结果：你好"), "你好");
        assert_eq!(normalize_model_output("```text\nhello\n```"), "hello");
        assert_eq!(normalize_model_output("  'quoted'  "), "quoted");
        assert_eq!(normalize_model_output("\""), "");
        assert_eq!(normalize_model_output("<transcript>你好。</transcript>"), "你好。");
    }

    #[test]
    fn text_that_only_looks_wrapped_inside_is_kept() {
        assert_eq!(normalize_model_output("He said \"hi\" to me"), "He said \"hi\" to me");
        assert_eq!(normalize_model_output("Results: 3 passed"), "Results: 3 passed");
    }
}
