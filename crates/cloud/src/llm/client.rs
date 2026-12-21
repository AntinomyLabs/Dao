//! Sends chat requests to the language model service chosen in Settings.

use std::net::IpAddr;

use reqwest::Url;
use reqwest::blocking::RequestBuilder;
use serde_json::{Map, Value};

use super::codec::Codec;
use super::{ChatRequest, Completion, LlmError, Provider};
use crate::failure::Failure;
use crate::http;

/// A language model service with the user's key, ready to send requests. Cheap to build: make
/// one per dictation from the current settings.
#[derive(Clone)]
pub struct ChatClient {
    codec: &'static dyn Codec,
    endpoint: String,
    api_key: String,
    extra_fields: Map<String, Value>,
}

impl ChatClient {
    /// A client for `provider` at `base_url`: the provider's own, or the user's for Custom.
    /// Fails when a needed key is missing or the address is not HTTPS (plain HTTP only to this
    /// computer or the local network, for models the user runs).
    pub fn new(provider: &Provider, base_url: &str, api_key: &str) -> Result<Self, LlmError> {
        let api_key = api_key.trim();
        if api_key.is_empty() && provider.needs_key {
            return Err(LlmError::Setup("no API key".into()));
        }
        // the service would only answer "key rejected"; say which key it is instead
        if provider.id != "openrouter" && provider.id != "custom" && crate::transcription::is_openrouter_key(api_key) {
            return Err(LlmError::Setup(format!("this is an OpenRouter key; {} needs its own", provider.name)));
        }
        let base_url = base_url.trim();
        if !is_allowed(base_url) {
            return Err(LlmError::Setup("the address must start with https://".into()));
        }
        let extra_fields = serde_json::from_str(provider.extra_fields).unwrap_or_default();
        Ok(Self { codec: provider.codec, endpoint: endpoint(base_url), api_key: api_key.into(), extra_fields })
    }

    /// Sends one request and waits for the whole answer, at most `request.timeout`.
    pub fn send(&self, request: &ChatRequest<'_>) -> Result<Completion, LlmError> {
        if request.model.trim().is_empty() {
            return Err(LlmError::Setup("no model chosen".into()));
        }
        log::info!(
            "chat with {}: {} + {} characters, up to {} tokens",
            request.model,
            request.system_prompt.chars().count(),
            request.user_text.chars().count(),
            request.max_output_tokens,
        );
        let response = http::send(self.request(request))?;
        let completion = self.codec.completion(&response).ok_or(Failure::InvalidResponse)?;
        log::info!(
            "{} answered {} characters, finished by {}; {}",
            completion.model.as_deref().unwrap_or(request.model),
            completion.text.chars().count(),
            completion.finish_reason.as_deref().unwrap_or("?"),
            completion.usage.map_or("usage not given".into(), |usage| usage.to_string()),
        );
        Ok(completion)
    }

    fn request(&self, request: &ChatRequest<'_>) -> RequestBuilder {
        let mut body = self.codec.body(request);
        if let Value::Object(fields) = &mut body {
            fields.extend(self.extra_fields.clone());
        }
        let mut builder = http::client().post(&self.endpoint).json(&body).timeout(request.timeout);
        if !self.api_key.is_empty() {
            builder = builder.bearer_auth(&self.api_key);
        }
        for &(name, value) in self.codec.headers() {
            builder = builder.header(name, value);
        }
        builder
    }
}

/// HTTPS, or plain HTTP to this computer or the local network, where users run their own models.
pub(crate) fn is_allowed(base_url: &str) -> bool {
    let Ok(url) = Url::parse(base_url) else {
        return false;
    };
    url.scheme() == "https" || (url.scheme() == "http" && is_on_this_network(base_url))
}

/// The address is this computer or the local network: text sent there stays with the user.
pub fn is_on_this_network(base_url: &str) -> bool {
    let Some(host) = Url::parse(base_url.trim()).ok().and_then(|url| url.host_str().map(str::to_owned)) else {
        return false;
    };
    match host.trim_start_matches('[').trim_end_matches(']').parse::<IpAddr>() {
        Ok(IpAddr::V4(ip)) => ip.is_loopback() || ip.is_private() || ip.is_link_local(),
        Ok(IpAddr::V6(ip)) => ip.is_loopback() || ip.is_unique_local(),
        Err(_) => host == "localhost" || host.ends_with(".local"),
    }
}

/// The chat completions address under a base URL, unless the URL already is one.
fn endpoint(base_url: &str) -> String {
    let base = base_url.trim_end_matches('/');
    if base.ends_with("chat/completions") { base.to_owned() } else { format!("{base}/chat/completions") }
}

#[cfg(test)]
mod tests {

    #[test]
    fn an_openrouter_key_under_another_service_is_named() {
        let vercel = crate::llm::provider("vercel").unwrap();
        let error = ChatClient::new(vercel, vercel.base_url, "sk-or-v1-abc").err().unwrap();
        assert_eq!(error.to_string(), "this is an OpenRouter key; Vercel AI Gateway needs its own");
        let openrouter = crate::llm::provider("openrouter").unwrap();
        assert!(ChatClient::new(openrouter, openrouter.base_url, "sk-or-v1-abc").is_ok());
    }
    use std::time::Duration;

    use super::*;
    use crate::llm::provider;

    const REQUEST: ChatRequest<'static> = ChatRequest {
        model: "m",
        system_prompt: "Clean up the dictation.",
        user_text: "我想用配森解析杰森",
        max_output_tokens: 192,
        timeout: Duration::from_secs(5),
    };

    fn client(id: &str) -> ChatClient {
        let provider = provider(id).unwrap();
        ChatClient::new(provider, provider.base_url, " test-key\n").unwrap()
    }

    fn sent(client: &ChatClient) -> (reqwest::blocking::Request, Value) {
        let request = client.request(&REQUEST).build().unwrap();
        let body = serde_json::from_slice(request.body().unwrap().as_bytes().unwrap()).unwrap();
        (request, body)
    }

    #[test]
    fn requests_go_to_chat_completions_with_the_key() {
        let (request, body) = sent(&client("inferenceNet"));
        assert_eq!(request.url().as_str(), "https://api.inference.net/v1/chat/completions");
        assert_eq!(request.headers()["authorization"], "Bearer test-key");
        assert_eq!(request.timeout(), Some(&Duration::from_secs(5)));
        assert!(request.headers().get("x-title").is_none());
        assert!(body.get("reasoning").is_none() && body.get("response_format").is_none());
        assert_eq!(body["messages"][1]["content"], "我想用配森解析杰森");
    }

    #[test]
    fn openrouter_gets_its_switches_and_attribution() {
        let (request, body) = sent(&client("openrouter"));
        assert_eq!(request.url().as_str(), "https://openrouter.ai/api/v1/chat/completions");
        assert_eq!(request.headers()["x-title"], http::APP_NAME);
        assert_eq!(body["provider"]["sort"], "latency");
    }

    #[test]
    fn vercel_asks_for_no_reasoning_and_the_quickest_provider() {
        let (request, body) = sent(&client("vercel"));
        assert_eq!(request.url().as_str(), "https://ai-gateway.vercel.sh/v1/chat/completions");
        assert_eq!(request.headers()["authorization"], "Bearer test-key");
        assert_eq!(body["reasoning"]["enabled"], false);
        assert_eq!(body["providerOptions"]["gateway"]["sort"], "ttft");
        assert_eq!(body["providerOptions"]["gateway"]["order"], serde_json::json!(["token-pass"]), "Token Pass first");
    }

    #[test]
    fn a_local_model_without_a_key_gets_no_authorization_header() {
        let local = provider("local").unwrap();
        let client = ChatClient::new(local, local.base_url, "").unwrap();
        let (request, _) = sent(&client);
        assert_eq!(request.url().as_str(), "http://localhost:11434/v1/chat/completions");
        assert!(request.headers().get("authorization").is_none());
    }

    #[test]
    fn deepseek_has_thinking_turned_off() {
        let (request, body) = sent(&client("deepseek"));
        assert_eq!(request.url().as_str(), "https://api.deepseek.com/chat/completions");
        assert_eq!(body["thinking"]["type"], "disabled");
        assert_eq!(body["model"], "m");
    }

    #[test]
    fn the_endpoint_is_built_from_any_form_of_base_url() {
        assert_eq!(endpoint("https://example.com/v1/"), "https://example.com/v1/chat/completions");
        assert_eq!(endpoint("https://example.com/v1/chat/completions"), "https://example.com/v1/chat/completions");
    }

    #[test]
    fn plain_http_only_to_this_computer_or_the_local_network() {
        let custom = provider("custom").unwrap();
        let new = |url| ChatClient::new(custom, url, "key").map(|client| client.endpoint);
        assert_eq!(new("http://localhost:11434/v1"), Ok("http://localhost:11434/v1/chat/completions".into()));
        assert!(new("http://[::1]:8080").is_ok());
        assert!(new("http://192.168.1.20:8000/v1").is_ok());
        assert!(new("http://10.0.0.5/v1").is_ok());
        assert!(new("http://gpu-box.local:1234/v1").is_ok());
        assert!(matches!(new("http://example.com/v1"), Err(LlmError::Setup(_))));
        assert!(matches!(new("http://8.8.8.8/v1"), Err(LlmError::Setup(_))));
        assert!(matches!(new(""), Err(LlmError::Setup(_))));
    }

    #[test]
    fn a_key_is_needed_only_where_the_service_needs_one() {
        let no_key = |id| ChatClient::new(provider(id).unwrap(), "https://example.com", " ").err();
        assert_eq!(no_key("openrouter"), Some(LlmError::Setup("no API key".into())));
        assert_eq!(no_key("vercel"), Some(LlmError::Setup("no API key".into())));
        assert_eq!(no_key("local"), None);
        assert_eq!(no_key("custom"), None);
    }

    #[test]
    fn a_request_without_a_model_is_not_sent() {
        let request = ChatRequest { model: " ", ..REQUEST };
        assert_eq!(client("openai").send(&request).err(), Some(LlmError::Setup("no model chosen".into())));
    }
}
