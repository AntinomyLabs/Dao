//! OpenAI's chat completions format, which most services accept as it is.

use serde_json::{Value, json};

use super::Codec;
use crate::llm::{ChatRequest, Completion, Usage};

/// OpenAI's chat completions format, as most services speak it.
pub struct OpenAi;

/// The same as OpenAI itself speaks it: its newer models refuse `max_tokens`, which the others
/// still know the limit by.
pub struct OpenAiItself;

impl Codec for OpenAiItself {
    fn body(&self, request: &ChatRequest<'_>) -> Value {
        let mut body = OpenAi.body(request);
        if let Some(fields) = body.as_object_mut()
            && let Some(limit) = fields.remove("max_tokens")
        {
            fields.insert("max_completion_tokens".into(), limit);
        }
        body
    }

    fn completion(&self, body: &[u8]) -> Option<Completion> {
        OpenAi.completion(body)
    }
}

impl Codec for OpenAi {
    fn body(&self, request: &ChatRequest<'_>) -> Value {
        json!({
            "model": request.model,
            "messages": [
                {"role": "system", "content": request.system_prompt},
                {"role": "user", "content": request.user_text},
            ],
            "max_tokens": request.max_output_tokens,
        })
    }

    fn completion(&self, body: &[u8]) -> Option<Completion> {
        // Only the text has to be as expected: a service that counts its tokens another way has
        // answered all the same.
        let response: Value = serde_json::from_slice(body).ok()?;
        let choice = response["choices"].get(0)?;
        let word = |value: &Value| value.as_str().map(str::to_owned);
        Some(Completion {
            text: text(choice["message"].as_object()?.get("content"))?,
            finish_reason: word(&choice["finish_reason"]),
            model: word(&response["model"]),
            usage: usage(&response["usage"]),
        })
    }
}

/// The text in a message's `content`, or None if that is nothing we know.
fn text(content: Option<&Value>) -> Option<String> {
    match content {
        // a reasoning model spent the whole budget thinking
        None | Some(Value::Null) => Some(String::new()),
        Some(Value::String(text)) => Some(text.clone()),
        // in parts, of which some may be what the model thought
        Some(Value::Array(parts)) => {
            Some(parts.iter().filter(|part| part["type"] == "text").filter_map(|part| part["text"].as_str()).collect())
        }
        Some(_) => None,
    }
}

/// What can be read of it. The price is a number at OpenRouter and Vercel; others may write it as
/// text, or as an object of their own.
fn usage(usage: &Value) -> Option<Usage> {
    let count = |value: &Value| value.as_u64().and_then(|n| u32::try_from(n).ok()).unwrap_or(0);
    usage.is_object().then(|| Usage {
        input: count(&usage["prompt_tokens"]),
        cached: count(&usage["prompt_tokens_details"]["cached_tokens"]),
        output: count(&usage["completion_tokens"]),
        cost: usage["cost"].as_f64().or_else(|| usage["cost"].as_str()?.trim().parse().ok()),
    })
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use super::*;

    #[test]
    fn the_body_has_the_model_both_messages_and_the_budget_only() {
        let request = ChatRequest {
            model: "gpt-4o-mini",
            system_prompt: "Clean up the dictation.",
            user_text: "我想用配森解析杰森",
            max_output_tokens: 192,
            timeout: Duration::from_secs(5),
        };
        assert_eq!(
            OpenAi.body(&request),
            json!({
                "model": "gpt-4o-mini",
                "messages": [
                    {"role": "system", "content": "Clean up the dictation."},
                    {"role": "user", "content": "我想用配森解析杰森"},
                ],
                "max_tokens": 192,
            })
        );
    }

    #[test]
    fn the_answer_comes_back_untouched_with_its_finish_reason() {
        let body = r#"{"model":"test-model","choices":[{"message":{"role":"assistant","content":"Corrected text: 我用 Python。"},"finish_reason":"stop"}],"usage":{"prompt_tokens":11}}"#;
        assert_eq!(
            OpenAi.completion(body.as_bytes()),
            Some(Completion {
                text: "Corrected text: 我用 Python。".into(),
                finish_reason: Some("stop".into()),
                model: Some("test-model".into()),
                usage: Some(Usage { input: 11, ..Usage::default() }),
            })
        );
    }

    #[test]
    fn usage_counts_cached_tokens_and_the_price() {
        // As Vercel AI Gateway answered a cleanup.
        let body = r#"{"model":"m","choices":[{"message":{"content":"好"},"finish_reason":"stop"}],"usage":{"prompt_tokens":2700,"completion_tokens":8,"prompt_tokens_details":{"cached_tokens":896,"audio_tokens":0},"cost":2.78e-05,"market_cost":0.000278}}"#;
        let usage = OpenAi.completion(body.as_bytes()).unwrap().usage.unwrap();
        assert_eq!(usage, Usage { input: 2700, cached: 896, output: 8, cost: Some(2.78e-05) });
        assert_eq!(usage.to_string(), "2700 tokens in (896 cached), 8 out, $0.000028");
    }

    #[test]
    fn an_answer_in_parts_is_put_together_without_the_thinking() {
        let body = r#"{"choices":[{"message":{"content":[
            {"type":"thinking","thinking":[{"type":"text","text":"The user means Python."}]},
            {"type":"reasoning","text":"So it is Python."},
            {"type":"text","text":"我用 "},{"type":"text","text":"Python。"}]},"finish_reason":"stop"}]}"#;
        assert_eq!(OpenAi.completion(body.as_bytes()).unwrap().text, "我用 Python。");
        assert_eq!(OpenAi.completion(br#"{"choices":[{"message":{"content":42}}]}"#), None);
    }

    #[test]
    fn a_usage_written_another_way_does_not_cost_the_answer() {
        let cost = |usage: &str| {
            let body = format!(r#"{{"choices":[{{"message":{{"content":"好"}}}}],"usage":{usage}}}"#);
            let completion = OpenAi.completion(body.as_bytes()).unwrap();
            assert_eq!(completion.text, "好");
            completion.usage.map(|usage| (usage.input, usage.cost))
        };
        assert_eq!(cost(r#"{"prompt_tokens":11,"cost":"0.25"}"#), Some((11, Some(0.25))));
        assert_eq!(cost(r#"{"prompt_tokens":11,"cost":{"total":0.25}}"#), Some((11, None)));
        assert_eq!(cost(r#"{"prompt_tokens":-1,"prompt_tokens_details":[]}"#), Some((0, None)));
        assert_eq!(cost(r#""unknown""#), None);
    }

    #[test]
    fn a_reasoning_only_answer_is_empty_text_cut_off_by_length() {
        let body = r#"{"model":"reasoning-model","choices":[{"message":{"role":"assistant","content":null,"reasoning":"thinking only"},"finish_reason":"length"}]}"#;
        let completion = OpenAi.completion(body.as_bytes()).unwrap();
        assert_eq!((completion.text.as_str(), completion.finish_reason.as_deref()), ("", Some("length")));
    }

    #[test]
    fn an_answer_without_choices_is_unreadable() {
        assert_eq!(OpenAi.completion(br#"{"model":"m","choices":[]}"#), None);
        assert_eq!(OpenAi.completion(br#"{"error":{"message":"overloaded"}}"#), None);
    }
}
