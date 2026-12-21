//! Reads a `/models` answer. One reader serves every service: OpenRouter and Vercel add a kind,
//! a name and prices to each entry, while OpenAI, DeepSeek, Ollama and the like give only ids,
//! so for those the id alone tells what a model is for.

use std::collections::HashSet;

use serde::{Deserialize, Deserializer};
use serde_json::Value;

use super::{CatalogModel, Kind};

#[derive(Deserialize)]
struct List {
    data: Vec<Entry>,
}

#[derive(Deserialize)]
struct Entry {
    id: String,
    #[serde(default)]
    name: Option<String>,
    #[serde(default)]
    created: Option<i64>,
    /// Vercel's catalog was all added on one day; this says when each model came out.
    #[serde(default)]
    released: Option<i64>,
    /// Vercel: "language", "transcription", "image", …
    #[serde(default, rename = "type")]
    kind: Option<String>,
    /// OpenRouter: what the model puts out.
    #[serde(default)]
    architecture: Option<Architecture>,
    #[serde(default)]
    pricing: Option<Pricing>,
    /// Vercel: "all" when every provider of the model promises not to train on requests.
    #[serde(default)]
    no_training: Option<String>,
}

#[derive(Deserialize)]
struct Architecture {
    #[serde(default)]
    output_modalities: Vec<String>,
}

/// US dollars per token (per second of audio for most speech models), as text or a number.
/// OpenRouter says prompt and completion, Vercel input and output.
#[derive(Deserialize)]
struct Pricing {
    #[serde(default, alias = "input", deserialize_with = "price")]
    prompt: Option<f64>,
    #[serde(default, alias = "output", deserialize_with = "price")]
    completion: Option<f64>,
}

/// Words in the ids of models that do not write text from text, for lists that say nothing more.
const NOT_TEXT: [&str; 14] = [
    "embed",
    "tts",
    "whisper",
    "transcribe",
    "dall-e",
    "image",
    "moderation",
    "realtime",
    "audio",
    "search",
    "davinci",
    "babbage",
    "sora",
    "rerank",
];
/// Words in the ids of speech-to-text models, for the same lists.
const SPEECH: [&str; 4] = ["transcribe", "whisper", "asr", "stt"];
/// Speech models that do not answer one upload at once: streamed, live or queued.
const NOT_ONE_UPLOAD: [&str; 4] = ["batch", "realtime", "-live", "diarize"];

/// The usable models in a `/models` answer, or `None` when it is not one.
pub(super) fn models(body: &[u8], kind: Kind) -> Option<Vec<CatalogModel>> {
    let list: List = serde_json::from_slice(body).ok()?;
    Some(list.data.into_iter().filter(|entry| entry.serves(kind)).map(|entry| entry.into_model(kind)).collect())
}

impl Entry {
    fn serves(&self, kind: Kind) -> bool {
        let id = self.id.to_ascii_lowercase();
        let outputs = self.architecture.as_ref().map(|a| a.output_modalities.as_slice()).unwrap_or_default();
        let described = self.kind.is_some() || !outputs.is_empty();
        match kind {
            Kind::Language => {
                if id.ends_with("batch") {
                    return false;
                }
                if let Some(model_kind) = &self.kind {
                    return model_kind == "language";
                }
                if !outputs.is_empty() {
                    return outputs == ["text"];
                }
                !NOT_TEXT.iter().any(|word| id.contains(word))
            }
            Kind::Speech => {
                if NOT_ONE_UPLOAD.iter().any(|word| id.contains(word)) {
                    return false;
                }
                if described {
                    return self.kind.as_deref() == Some("transcription")
                        || outputs.iter().any(|o| o == "transcription");
                }
                SPEECH.iter().any(|word| id.contains(word))
            }
        }
    }

    fn into_model(self, kind: Kind) -> CatalogModel {
        let (prompt, completion) = self.pricing.map_or((None, None), |p| (p.prompt, p.completion));
        let per_million = |price: Option<f64>| price.map(|p| p * 1_000_000.0);
        let (price_in, price_out, price_per_minute) = match kind {
            Kind::Language => (per_million(prompt), per_million(completion), None),
            // Most speech models are priced per second of audio. A few are priced per token or
            // per hour instead, and those are better left without a price than shown a wrong one.
            Kind::Speech => {
                let per_second = prompt.filter(|p| *p > 0.0 && p * 60.0 <= 0.1 && completion.unwrap_or(0.0) == 0.0);
                (None, None, per_second.map(|p| p * 60.0))
            }
        };
        CatalogModel {
            name: self.name.filter(|name| !name.trim().is_empty()).unwrap_or_else(|| self.id.clone()),
            id: self.id,
            price_in,
            price_out,
            price_per_minute,
            no_training: self.no_training.as_deref() == Some("all"),
            family: None,
            note: String::new(),
            created: self.released.or(self.created).unwrap_or(0),
            word_hints: None,
        }
    }
}

/// The ids in OpenRouter's speech model list (`/audio/transcriptions/models`) whose output
/// takes `keyterms`, or `None` when it is not that list.
pub(super) fn models_taking_keyterms(body: &[u8]) -> Option<HashSet<String>> {
    let list: Value = serde_json::from_slice(body).ok()?;
    let takes = |model: &Value| {
        model["output_modalities"].as_array().is_some_and(|outputs| {
            outputs.iter().any(|output| output["supported_parameters"].get("keyterms").is_some())
        })
    };
    let models = list["data"].as_array()?;
    Some(
        models
            .iter()
            .filter(|model| takes(model))
            .filter_map(|model| model["id"].as_str().map(str::to_owned))
            .collect(),
    )
}

fn price<'de, D: Deserializer<'de>>(deserializer: D) -> Result<Option<f64>, D::Error> {
    Ok(match Value::deserialize(deserializer)? {
        Value::String(text) => text.trim().parse().ok(),
        Value::Number(number) => number.as_f64(),
        _ => None,
    }
    .filter(|price: &f64| price.is_finite() && *price >= 0.0))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ids(body: &str, kind: Kind) -> Vec<String> {
        models(body.as_bytes(), kind).unwrap().into_iter().map(|m| m.id).collect()
    }

    #[test]
    fn openrouter_text_models_keep_their_name_and_price() {
        let body = r#"{"data": [
            {"id": "qwen/qwen3.8-flash", "name": "Qwen: Qwen3.8 Flash", "created": 5,
             "architecture": {"output_modalities": ["text"]}, "pricing": {"prompt": "0.0000003", "completion": "0.0000012"}},
            {"id": "google/image-maker", "architecture": {"output_modalities": ["image", "text"]}},
            {"id": "deepseek/deepseek-v4.1-flash:batch", "architecture": {"output_modalities": ["text"]}}
        ]}"#;
        let models = models(body.as_bytes(), Kind::Language).unwrap();
        assert_eq!(models.len(), 1);
        let qwen = &models[0];
        assert_eq!((qwen.name.as_str(), qwen.created), ("Qwen: Qwen3.8 Flash", 5));
        assert!((qwen.price_in.unwrap() - 0.3).abs() < 1e-9 && (qwen.price_out.unwrap() - 1.2).abs() < 1e-9);
    }

    #[test]
    fn vercel_language_models_say_whether_they_train() {
        let body = r#"{"object": "list", "data": [
            {"id": "deepseek/deepseek-v4.1-flash", "type": "language", "created": 1, "released": 9, "no_training": "all",
             "pricing": {"input": "0.0000003", "output": "0.0000012"}},
            {"id": "alibaba/happywan", "type": "video"},
            {"id": "openai/gpt-transcribe", "type": "transcription"}
        ]}"#;
        let models = models(body.as_bytes(), Kind::Language).unwrap();
        assert_eq!(models.len(), 1);
        assert!(models[0].no_training);
        assert_eq!(models[0].created, 9, "the release date, not the catalog's");
        assert!((models[0].price_in.unwrap() - 0.3).abs() < 1e-9);
    }

    #[test]
    fn plain_lists_are_sorted_out_by_id() {
        let body = r#"{"data": [{"id": "gpt-5.4-nano"}, {"id": "text-embedding-3-small"}, {"id": "gpt-transcribe"},
            {"id": "gpt-realtime-whisper"}, {"id": "qwen3:8b", "owned_by": "library"}]}"#;
        assert_eq!(ids(body, Kind::Language), ["gpt-5.4-nano", "qwen3:8b"]);
        assert_eq!(ids(body, Kind::Speech), ["gpt-transcribe"], "realtime is not one upload");
    }

    #[test]
    fn speech_prices_are_per_minute_when_they_are_per_second() {
        let body = r#"{"data": [
            {"id": "openai/gpt-transcribe", "architecture": {"output_modalities": ["transcription"]}, "pricing": {"prompt": "0.000075", "completion": "0"}},
            {"id": "microsoft/mai-transcribe-2", "architecture": {"output_modalities": ["transcription"]}, "pricing": {"prompt": "0.1", "completion": "0"}},
            {"id": "qwen/asr-flash", "architecture": {"output_modalities": ["transcription"]}, "pricing": {"prompt": "0.00000015", "completion": "0.00000047"}},
            {"id": "mistralai/voxtral-small-transcribe-3-0:batch", "architecture": {"output_modalities": ["transcription"]}}
        ]}"#;
        let models = models(body.as_bytes(), Kind::Speech).unwrap();
        let prices: Vec<_> = models.iter().map(|m| m.price_per_minute.map(|p| (p * 10_000.0).round())).collect();
        assert_eq!(prices, [Some(45.0), None, None]);
    }

    #[test]
    fn models_that_take_keyterms_are_read_from_their_parameters() {
        let body = r#"{"data": [
            {"id": "openai/gpt-transcribe", "output_modalities": [{"type": "transcription",
             "supported_parameters": {"response_format": {"type": "enum"}, "keyterms": {"type": "array"}}}]},
            {"id": "qwen/qwen3-asr-1.7b", "output_modalities": [{"type": "transcription",
             "supported_parameters": {"response_format": {"type": "enum"}}}]}
        ]}"#;
        let taking = models_taking_keyterms(body.as_bytes()).unwrap();
        assert_eq!(taking, HashSet::from(["openai/gpt-transcribe".to_owned()]));
        assert!(models_taking_keyterms(b"[]").is_none());
    }

    #[test]
    fn an_answer_that_is_not_a_list_is_none() {
        assert!(models(b"<html>", Kind::Language).is_none());
        assert!(models(br#"{"error": "no"}"#, Kind::Language).is_none());
    }
}
