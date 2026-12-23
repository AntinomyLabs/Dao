//! What can go wrong with a request, and which of it the user has to fix in Settings.

use std::fmt;

use serde_json::Value;
use speech::RecognitionError;

use crate::llm::LlmError;

/// The longest message from a service that is passed on to the user.
const MESSAGE_LIMIT: usize = 180;

#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Failure {
    /// No complete answer in time.
    TimedOut,
    /// No connection, or it broke.
    Network,
    /// An error status, with the service's message (empty if it gave none).
    Status(u16, String),
    /// Sent on to another server, which is not asked: see `http`.
    Redirected,
    /// An answer that is not in the expected shape.
    InvalidResponse,
}

impl Failure {
    pub(crate) fn from_transport(error: &reqwest::Error) -> Self {
        if error.is_timeout() { Self::TimedOut } else { Self::Network }
    }

    pub(crate) fn from_status(status: u16, body: &[u8]) -> Self {
        if (300..400).contains(&status) { Self::Redirected } else { Self::Status(status, service_message(body)) }
    }

    /// The short reason to show when the user has to fix something: the key, credits, the
    /// model. None for trouble that may pass, such as a timeout, a rate limit or a server error.
    pub(crate) fn setup_reason(&self) -> Option<&'static str> {
        let (status, message) = match self {
            Self::Status(status, message) => (status, message),
            Self::Redirected => return Some("the address leads to another server"),
            Self::TimedOut | Self::Network | Self::InvalidResponse => return None,
        };
        match status {
            401 => Some("API key rejected"),
            // OpenRouter sets credit aside for each request under way, so two at once can pass a
            // small limit that has room for both. It clears as soon as the other one is done.
            402 if message.contains("in-flight") => None,
            402 => Some("no credits left"),
            // OpenAI's way of saying there is no credit; other 429s are rate limits.
            429 if message.contains("exceeded your current quota") => Some("no credits left"),
            403 if message.to_lowercase().contains("limit") => Some("key spending limit reached"),
            // Not offered where the request came from (a VPN that is off): the service says it best.
            403 if ["country", "region", "territory"].iter().any(|word| message.to_lowercase().contains(word)) => None,
            403 if ["model", "permission", "access"].iter().any(|word| message.to_lowercase().contains(word)) => {
                Some("key can't use this model")
            }
            // OpenRouter, when no provider of the model keeps to "data_collection": "deny".
            404 if message.contains("data policy") => Some("only providers that may train on it serve this model"),
            // OpenRouter names no model when none of its providers has it.
            404 if ["model", "no endpoints found"].iter().any(|words| message.to_lowercase().contains(words)) => {
                Some("model not found")
            }
            // A server is there, and knows no such call: the "/v1" is missing, most likely.
            404 => Some("no service at this address"),
            400 if is_unknown_model(&message.to_lowercase()) => Some("model not found"),
            _ => None,
        }
    }

    /// What to tell the user.
    pub(crate) fn reason(&self) -> String {
        self.setup_reason().map_or_else(|| self.to_string(), str::to_owned)
    }
}

impl fmt::Display for Failure {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::TimedOut => f.write_str("timed out"),
            Self::Network => f.write_str("network error"),
            Self::Status(status, message) if message.is_empty() => write!(f, "HTTP {status}"),
            Self::Status(status, message) => write!(f, "HTTP {status}: {message}"),
            Self::Redirected => f.write_str("sent on to another server"),
            Self::InvalidResponse => f.write_str("invalid response"),
        }
    }
}

impl From<Failure> for RecognitionError {
    fn from(failure: Failure) -> Self {
        match failure.setup_reason() {
            Some(reason) => Self::Setup(reason.into()),
            None => Self::Transient(failure.to_string()),
        }
    }
}

impl From<Failure> for LlmError {
    fn from(failure: Failure) -> Self {
        match failure.setup_reason() {
            Some(reason) => Self::Setup(reason.into()),
            None => Self::Transient(failure.to_string()),
        }
    }
}

/// Some services answer HTTP 400 to a model they do not have, or no longer have.
fn is_unknown_model(message: &str) -> bool {
    message.contains("model")
        && ["not exist", "not found", "no such", "unknown model", "invalid model", "not a valid model"]
            .iter()
            .any(|words| message.contains(words))
}

/// The message in an error body, shortened: `{"error": {"message": "…"}}`, `{"error": "…"}` or,
/// as vLLM has it, `{"message": "…"}`.
fn service_message(body: &[u8]) -> String {
    let Ok(json) = serde_json::from_slice::<Value>(body) else {
        return String::new();
    };
    let error = &json["error"];
    let message = error["message"].as_str().or(error.as_str()).or(json["message"].as_str()).unwrap_or_default();
    message.trim().chars().take(MESSAGE_LIMIT).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn status(code: u16, body: &str) -> Failure {
        Failure::from_status(code, body.as_bytes())
    }

    #[test]
    fn what_the_user_must_fix_is_a_setup_problem() {
        let reason = |code, body| status(code, body).setup_reason();
        assert_eq!(reason(401, r#"{"error":{"message":"Incorrect API key provided"}}"#), Some("API key rejected"));
        assert_eq!(reason(402, r#"{"error":{"message":"Insufficient credits"}}"#), Some("no credits left"));
        assert_eq!(
            reason(
                402,
                r#"{"error":{"message":"This request would exceed your available credits given your current in-flight requests."}}"#
            ),
            None,
            "it passes once the other request is done"
        );
        assert_eq!(
            reason(
                429,
                r#"{"error":{"message":"You exceeded your current quota, please check your plan and billing details."}}"#
            ),
            Some("no credits left")
        );
        assert_eq!(reason(403, r#"{"error":{"message":"Key limit exceeded"}}"#), Some("key spending limit reached"));
        assert_eq!(
            reason(403, r#"{"error":{"message":"Access denied for model x."}}"#),
            Some("key can't use this model")
        );
        assert_eq!(reason(403, r#"{"error":{"message":"Country, region, or territory not supported"}}"#), None);
        assert_eq!(reason(403, "<html>blocked by the firewall</html>"), None, "not the service's answer");
        assert_eq!(reason(400, r#"{"error":{"message":"Model Not Exist"}}"#), Some("model not found"));
        assert_eq!(reason(400, r#"{"error":{"message":"keyterms not supported for this model"}}"#), None);
        assert_eq!(
            reason(
                404,
                r#"{"error":{"message":"No endpoints found matching your data policy (Paid model training)."}}"#
            ),
            Some("only providers that may train on it serve this model")
        );
    }

    #[test]
    fn the_model_is_blamed_only_when_the_answer_names_it() {
        let reason = |body| status(404, body).setup_reason();
        for unknown_model in [
            r#"{"error":{"message":"model \"qwen3\" not found, try pulling it first","type":"api_error"}}"#,
            r#"{"error":{"message":"The model `x` does not exist","code":"model_not_found"}}"#,
            r#"{"error":{"message":"No endpoints found for x/y.","code":404}}"#,
            r#"{"object":"error","message":"The model `x` does not exist.","code":404}"#,
        ] {
            assert_eq!(reason(unknown_model), Some("model not found"), "{unknown_model}");
        }
        // as Ollama and llama.cpp answer a call without the /v1
        for unknown_call in ["", "404 page not found", r#"{"error":{"message":"File Not Found","code":404}}"#] {
            assert_eq!(reason(unknown_call), Some("no service at this address"), "{unknown_call}");
        }
    }

    #[test]
    fn a_way_to_another_server_is_for_the_user_to_fix() {
        assert_eq!(status(308, "").reason(), "the address leads to another server");
    }

    #[test]
    fn rate_limits_server_errors_and_timeouts_may_pass() {
        let limited =
            status(429, r#"{"error":{"message":"Rate limit exceeded: free-models-per-day. Add credits.","code":429}}"#);
        assert_eq!(limited.setup_reason(), None);
        assert_eq!(limited.reason(), "HTTP 429: Rate limit exceeded: free-models-per-day. Add credits.");
        assert_eq!(status(503, "<html>busy</html>").reason(), "HTTP 503");
        assert!(
            matches!(RecognitionError::from(Failure::TimedOut), RecognitionError::Transient(m) if m == "timed out")
        );
        assert_eq!(LlmError::from(status(401, "")), LlmError::Setup("API key rejected".into()));
    }

    #[test]
    fn only_the_service_message_is_kept_and_it_is_shortened() {
        let body = format!(r#"{{"error":{{"message":"{}","code":400}},"user_id":"not-passed-on"}}"#, "长".repeat(300));
        let Failure::Status(_, message) = status(400, &body) else { unreachable!() };
        assert_eq!(message.chars().count(), MESSAGE_LIMIT);
        assert!(!message.contains("not-passed-on"));
        assert_eq!(status(400, r#"{"error":"bad request"}"#), Failure::Status(400, "bad request".into()));
    }
}
