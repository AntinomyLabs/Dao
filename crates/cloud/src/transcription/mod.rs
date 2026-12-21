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
/// The longest a short recognition may take. A long recording gets more, see [`time_limit`].
const TIMEOUT: Duration = Duration::from_secs(15);
/// For the key checks, which upload nothing.
const CHECK_TIMEOUT: Duration = Duration::from_secs(10);

const NO_KEY: &str = "no API key";

fn require_key(api_key: &str) -> Result<&str, RecognitionError> {
    let key = api_key.trim();
    if key.is_empty() { Err(RecognitionError::Setup(NO_KEY.into())) } else { Ok(key) }
}

/// How long to wait for the text of `audio`: long recordings take longer to upload and to
/// recognize (three minutes took 8.5 s on a good connection), so the limit grows with them.
fn time_limit(audio: &Audio) -> Duration {
    TIMEOUT + Duration::from_secs_f32(audio.seconds() / 4.0)
}

/// A recording as it is uploaded, with the name services know its format by.
struct Encoded {
    bytes: Vec<u8>,
    format: &'static str,
}

/// As FLAC, which loses nothing in about half the bytes, or as WAV for services that
/// may not take FLAC.
fn encode(audio: &Audio, takes_flac: bool) -> Encoded {
    match audio.to_flac().filter(|_| takes_flac) {
        Some(bytes) => Encoded { bytes, format: "flac" },
        None => Encoded { bytes: audio.to_wav(), format: "wav" },
    }
}

/// What the services take at most; OpenRouter passes larger ones on to OpenAI and Groq only.
const LARGEST_UPLOAD: usize = 25 * 1024 * 1024;

/// Refuses a recording the service would refuse, before minutes go into uploading it. A model on
/// this computer has no such limit, and History keeps the recording for it.
fn check_size(recording: &Encoded) -> Result<(), RecognitionError> {
    let size = recording.bytes.len();
    if size <= LARGEST_UPLOAD {
        return Ok(());
    }
    Err(RecognitionError::Setup(format!("too long for this service ({} MB)", size / 1024 / 1024)))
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
    fn a_recording_the_service_would_refuse_is_not_sent() {
        let of = |bytes: usize| check_size(&Encoded { bytes: vec![0; bytes], format: "flac" });
        assert!(of(LARGEST_UPLOAD).is_ok());
        assert_eq!(of(LARGEST_UPLOAD + 1).unwrap_err().to_string(), "too long for this service (25 MB)");
    }

    #[test]
    fn a_longer_recording_may_take_longer() {
        let seconds = |n: usize| time_limit(&Audio::new(vec![0.0; n * 16_000])).as_secs();
        assert_eq!((seconds(0), seconds(20), seconds(600)), (15, 20, 165));
    }

    #[test]
    fn recordings_go_as_flac_where_it_is_taken() {
        let audio = Audio::new(vec![0.1; 16_000]);
        let flac = encode(&audio, true);
        assert_eq!((&flac.bytes[..4], flac.format), (&b"fLaC"[..], "flac"));
        let wav = encode(&audio, false);
        assert_eq!((&wav.bytes[..4], wav.format), (&b"RIFF"[..], "wav"));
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
