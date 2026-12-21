//! OpenRouter: OpenAI's format plus its own switches for speed, since dictation waits on the
//! answer.

use serde_json::{Value, json};

use super::{Codec, OpenAi};
use crate::http::APP_NAME;
use crate::llm::{ChatRequest, Completion};

/// OpenAI's format with thinking turned off and the fastest provider chosen.
pub struct OpenRouter;

impl Codec for OpenRouter {
    fn body(&self, request: &ChatRequest<'_>) -> Value {
        let mut body = OpenAi.body(request);
        body["reasoning"] = json!({"effort": reasoning_effort(request.model)});
        // The provider with the lowest recent latency instead of OpenRouter's price-weighted
        // choice, among those that do not train on what they are sent. Falling back to other
        // providers stays on.
        body["provider"] = json!({"sort": "latency", "data_collection": "deny"});
        body
    }

    fn completion(&self, body: &[u8]) -> Option<Completion> {
        OpenAi.completion(body)
    }

    fn headers(&self) -> &'static [(&'static str, &'static str)] {
        // Lets OpenRouter attribute the requests to the app.
        &[("X-Title", APP_NAME)]
    }
}

/// No thinking, except for GPT-OSS, whose endpoints refuse "none"; "low" keeps it short.
fn reasoning_effort(model: &str) -> &'static str {
    if model.to_lowercase().starts_with("openai/gpt-oss") { "low" } else { "none" }
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use super::*;

    fn body(model: &str) -> Value {
        OpenRouter.body(&ChatRequest {
            model,
            system_prompt: "Clean up the dictation.",
            user_text: "test",
            max_output_tokens: 192,
            timeout: Duration::from_secs(5),
        })
    }

    #[test]
    fn thinking_is_off_and_the_fastest_provider_is_chosen() {
        let body = body("qwen/qwen3.8-flash");
        assert_eq!(body["reasoning"], json!({"effort": "none"}));
        assert_eq!(body["provider"], json!({"sort": "latency", "data_collection": "deny"}));
        assert_eq!(body["max_tokens"], 192);
        assert!(body.get("response_format").is_none() && body.get("temperature").is_none());
    }

    #[test]
    fn gpt_oss_gets_low_reasoning_effort() {
        assert_eq!(body("openai/gpt-oss-120b")["reasoning"]["effort"], "low");
    }
}
