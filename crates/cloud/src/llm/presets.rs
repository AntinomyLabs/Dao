//! The language model services offered in Settings. A service that speaks OpenAI's format is
//! one more entry here.

use serde::Serialize;

use super::codec::{Codec, OpenAi, OpenAiItself, OpenRouter};
use crate::catalog::Family;

/// A language model service.
#[derive(Clone, Copy, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Provider {
    /// As stored in the settings, e.g. "openrouter".
    pub id: &'static str,
    pub name: &'static str,
    /// Empty for Custom, where the user enters one.
    pub base_url: &'static str,
    /// Families of models fast and cheap enough for Dictate, which runs on every sentence. The
    /// newest model of each is suggested from the service's own list; the first is the default.
    #[serde(skip)]
    pub families: &'static [Family],
    /// The model to use before the service's list has been read; empty for Local and Custom.
    pub fallback_model: &'static str,
    /// The service shows its model list to anyone, so it is read without the key.
    pub public_list: bool,
    pub note: &'static str,
    /// False for services that may run without one: a model on this computer or the user's own.
    pub needs_key: bool,
    /// A JSON object whose fields are added to every request body: the service's own switches.
    /// Empty for none.
    #[serde(skip)]
    pub extra_fields: &'static str,
    #[serde(skip)]
    pub codec: &'static dyn Codec,
}

impl Provider {
    /// The model to use until the user picks one; empty for Custom.
    pub fn default_model(&self) -> &'static str {
        self.fallback_model
    }

    /// The user says where it is: a model on this computer, or a service of their own choosing.
    /// Any other is at `base_url` and nowhere else.
    pub fn takes_address(&self) -> bool {
        matches!(self.id, "local" | "custom")
    }
}

/// In the order Settings lists them.
pub static PROVIDERS: [Provider; 7] = [
    Provider {
        id: "openrouter",
        name: "OpenRouter",
        base_url: "https://openrouter.ai/api/v1",
        // Small, cheap models picked for Dictate's latency budget (November 2026), a few of them
        // served by fast-inference providers.
        families: &[
            Family::new("qwen/qwen*-flash", ""),
            Family::new("anthropic/claude-haiku-*", ""),
            Family::new("z-ai/glm-*-flash", ""),
            Family::new("deepseek/deepseek-v*-flash", ""),
            Family::new("google/gemini-*-flash-lite", ""),
            Family::new("xiaomi/mimo-v*-flash", ""),
            Family::new("openai/gpt-*-nano", ""),
        ],
        fallback_model: "qwen/qwen3.8-flash",
        public_list: true,
        note: "Fast paid models suited to Dictate, about $0.0001 per sentence.",
        needs_key: true,
        extra_fields: "",
        codec: &OpenRouter,
    },
    Provider {
        id: "vercel",
        name: "Vercel AI Gateway",
        base_url: "https://ai-gateway.vercel.sh/v1",
        // Ids from the Gateway's catalog (December 2026): fast, cheap models.
        families: &[
            Family::new("deepseek/deepseek-v*-flash", ""),
            Family::new("alibaba/qwen*-flash", ""),
            Family::new("google/gemini-*-flash-lite", ""),
            Family::new("anthropic/claude-haiku-*", ""),
            Family::new("zai/glm-*-flash", ""),
            Family::new("openai/gpt-*-nano", ""),
        ],
        fallback_model: "deepseek/deepseek-v4.1-flash",
        public_list: true,
        note: "Many providers' models behind one key, routed to the quickest to answer.",
        needs_key: true,
        // No reasoning, and the provider with the shortest time to first token: Dictate waits.
        // Token Pass first when the team has one (it is promoted by default, but the docs leave
        // open whether a sort keeps it there), then the provider quickest to answer.
        extra_fields: r#"{"reasoning": {"enabled": false}, "providerOptions": {"gateway": {"order": ["token-pass"], "sort": "ttft"}}}"#,
        codec: &OpenAi,
    },
    Provider {
        id: "openai",
        name: "OpenAI",
        base_url: "https://api.openai.com/v1",
        families: &[Family::new("gpt-*-nano", ""), Family::new("gpt-*-mini", "")],
        fallback_model: "gpt-5.4-nano",
        public_list: false,
        note: "Stable OpenAI models.",
        needs_key: true,
        extra_fields: "",
        codec: &OpenAiItself,
    },
    Provider {
        id: "deepseek",
        name: "DeepSeek",
        base_url: "https://api.deepseek.com",
        families: &[Family::new("deepseek-v*-flash", ""), Family::new("deepseek-flash", "")],
        fallback_model: "deepseek-flash",
        public_list: false,
        note: "DeepSeek's own API, with thinking turned off so answers come in time.",
        needs_key: true,
        // Thinking is on by default there, and too slow for Dictate.
        extra_fields: r#"{"thinking": {"type": "disabled"}}"#,
        codec: &OpenAi,
    },
    Provider {
        id: "inferenceNet",
        name: "Inference.net",
        base_url: "https://api.inference.net/v1",
        families: &[Family::new("nvidia/nemotron*-super", ""), Family::new("glm-*", "")],
        fallback_model: "nvidia/nemotron3-super",
        public_list: false,
        note: "Inference.net's OpenAI-compatible API; Nemotron 3 Super by default.",
        needs_key: true,
        extra_fields: "",
        codec: &OpenAi,
    },
    Provider {
        id: "local",
        name: "Local model",
        // Ollama's address; LM Studio listens on http://localhost:1234/v1
        base_url: "http://localhost:11434/v1",
        families: &[],
        fallback_model: "",
        public_list: false,
        note: "A model running on this computer, e.g. with Ollama or LM Studio. Nothing leaves it.",
        needs_key: false,
        extra_fields: "",
        codec: &OpenAi,
    },
    Provider {
        id: "custom",
        name: "Custom",
        base_url: "",
        families: &[],
        fallback_model: "",
        public_list: false,
        note: "Any OpenAI-compatible service, such as one you host yourself.",
        needs_key: false,
        extra_fields: "",
        codec: &OpenAi,
    },
];

/// The provider stored in the settings as `id`.
pub fn provider(id: &str) -> Option<&'static Provider> {
    PROVIDERS.iter().find(|provider| provider.id == id)
}

#[cfg(test)]
mod tests {
    use serde_json::{Map, Value};

    use super::*;

    #[test]
    fn ids_match_the_settings_in_the_ui() {
        let ids: Vec<_> = PROVIDERS.iter().map(|provider| provider.id).collect();
        assert_eq!(ids, ["openrouter", "vercel", "openai", "deepseek", "inferenceNet", "local", "custom"]);
        assert_eq!(provider("deepseek").unwrap().default_model(), "deepseek-flash");
        assert_eq!(provider("custom").unwrap().default_model(), "");
        assert!(provider("openrouterFree").is_none());
    }

    #[test]
    fn extra_fields_are_json_objects() {
        for provider in &PROVIDERS {
            if !provider.extra_fields.is_empty() {
                serde_json::from_str::<Map<String, Value>>(provider.extra_fields).expect(provider.id);
            }
        }
    }

    #[test]
    fn presets_serialize_for_the_ui_without_their_wire_details() {
        let json = serde_json::to_value(provider("openrouter").unwrap()).unwrap();
        assert_eq!(json["baseUrl"], "https://openrouter.ai/api/v1");
        assert_eq!(json["fallbackModel"], "qwen/qwen3.8-flash");
        assert!(json.get("codec").is_none() && json.get("extraFields").is_none() && json.get("families").is_none());
    }
}
