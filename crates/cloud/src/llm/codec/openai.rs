//! OpenAI's chat completions format, which most services accept as it is.

use serde::Deserialize;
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
        #[derive(Deserialize)]
        struct Response {
            model: Option<String>,
            choices: Vec<Choice>,
            usage: Option<Tokens>,
        }
        #[derive(Deserialize)]
        struct Tokens {
            prompt_tokens: Option<u32>,
            completion_tokens: Option<u32>,
            prompt_tokens_details: Option<Details>,
            cost: Option<f64>,
        }
        #[derive(Deserialize)]
        struct Details {
            cached_tokens: Option<u32>,
        }
        #[derive(Deserialize)]
        struct Choice {
            message: Message,
            finish_reason: Option<String>,
        }
        #[derive(Deserialize)]
        struct Message {
            /// Null when a reasoning model spent the whole budget thinking.
            content: Option<String>,
        }

        let response: Response = serde_json::from_slice(body).ok()?;
        let choice = response.choices.into_iter().next()?;
        Some(Completion {
            text: choice.message.content.unwrap_or_default(),
            finish_reason: choice.finish_reason,
            model: response.model,
            usage: response.usage.map(|tokens| Usage {
                input: tokens.prompt_tokens.unwrap_or(0),
                cached: tokens.prompt_tokens_details.and_then(|details| details.cached_tokens).unwrap_or(0),
                output: tokens.completion_tokens.unwrap_or(0),
                cost: tokens.cost,
            }),
        })
    }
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
