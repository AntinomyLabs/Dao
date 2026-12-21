//! Online speech recognition. Each service is one module that implements [`speech::Recognizer`];
//! what they share is here and in `hints`.

mod hints;
mod openai;
mod openrouter;
mod presets;

use std::time::Duration;

use serde::Deserialize;
use speech::{Audio, RecognitionError};

use crate::failure::Failure;

pub use hints::{HINT_REFUSALS, HintRefusals};
pub use openai::OpenAiTranscriber;
pub use openrouter::{OpenRouterTranscriber, is_openrouter_key};
pub use presets::{OPENAI_FALLBACK, OPENAI_FAMILIES, OPENROUTER_FALLBACK, OPENROUTER_FAMILIES};

/// Below this a press was probably accidental: nothing is uploaded and nothing is recognized.
const MIN_SECONDS: f32 = 0.3;
/// The longest a recognition may take; past it the app falls back to on-device text.
const TIMEOUT: Duration = Duration::from_secs(15);
/// For the key checks, which upload nothing.
const CHECK_TIMEOUT: Duration = Duration::from_secs(10);

const NO_KEY: &str = "no API key";

fn require_key(api_key: &str) -> Result<&str, RecognitionError> {
    let key = api_key.trim();
    if key.is_empty() { Err(RecognitionError::Setup(NO_KEY.into())) } else { Ok(key) }
}

fn too_short(audio: &Audio) -> bool {
    audio.seconds() < MIN_SECONDS
}

/// The text in a successful answer, `{"text": "…"}`; both services answer the same way.
fn transcript(body: &[u8]) -> Result<String, Failure> {
    #[derive(Deserialize)]
    struct Transcript {
        text: String,
    }
    let transcript: Transcript = serde_json::from_slice(body).map_err(|_| Failure::InvalidResponse)?;
    Ok(transcript.text.trim().to_owned())
}

fn log_upload(service: &str, model: &str, audio: &Audio, bytes: usize, hints: usize) {
    log::info!("{service} recognition with {model}: {:.1} s of audio, {bytes} bytes, {hints} hints", audio.seconds());
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_missing_key_is_for_the_user_to_fix() {
        assert!(matches!(require_key("  \n"), Err(RecognitionError::Setup(reason)) if reason == NO_KEY));
        assert_eq!(require_key(" sk-test\n").unwrap(), "sk-test");
    }

    #[test]
    fn accidental_taps_are_too_short_to_send() {
        assert!(too_short(&Audio::new(vec![0.0; 1_600])));
        assert!(!too_short(&Audio::new(vec![0.0; 16_000])));
    }

    #[test]
    fn the_transcript_is_read_from_the_answer() {
        assert_eq!(
            transcript(r#"{"text":" 写入 Redis 缓存\n","usage":{"seconds":1.0}}"#.as_bytes()),
            Ok("写入 Redis 缓存".into())
        );
        assert_eq!(transcript(b"<html>"), Err(Failure::InvalidResponse));
    }
}
