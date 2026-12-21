//! OpenAI's speech to text: a multipart upload that takes several languages, word hints and a
//! prompt.

use std::time::Duration;

use dictation::Language;
use reqwest::blocking::multipart::{Form, Part};
use speech::{Audio, RecognitionError, RecognitionRequest, Recognizer};

use super::{
    CHECK_TIMEOUT, Encoded, HINT_REFUSALS, NO_KEY, check_size, encode, hints, is_openrouter_key, log_upload,
    require_key, time_limit, too_short, transcript,
};
use crate::failure::Failure;
use crate::http;

const MODELS: &str = "https://api.openai.com/v1/models";

/// Online recognition by OpenAI. Build it from the settings; the model is
/// [`OPENAI_FALLBACK`](super::OPENAI_FALLBACK) until the user picks another.
#[derive(Clone)]
pub struct OpenAiTranscriber {
    pub api_key: String,
    pub model: String,
}

impl OpenAiTranscriber {
    /// Where recordings are uploaded; pass it to [`warm`](crate::warm) when recording starts.
    pub const ENDPOINT: &str = "https://api.openai.com/v1/audio/transcriptions";

    /// Verifies the key, and that it can use the model, without uploading audio. `Ok` holds a
    /// line to show, `Err` the reason it failed.
    pub fn check_key(&self) -> Result<String, String> {
        let key = self.api_key.trim();
        if key.is_empty() {
            return Err(NO_KEY.into());
        }
        // A key pasted under the wrong service is the most likely mistake; say so directly.
        if is_openrouter_key(key) {
            return Err("this is an OpenRouter key: choose OpenRouter".into());
        }
        let lookup = http::client().get(format!("{MODELS}/{}", self.model)).bearer_auth(key).timeout(CHECK_TIMEOUT);
        http::send(lookup).map_err(|failure| failure.reason())?;
        Ok(format!("Key works. {} is available.", self.model))
    }

    fn form(&self, recording: &Encoded, language: Language, hints: &[&str], prompt: Option<&str>) -> Form {
        let mut form = Form::new().text("model", self.model.clone()).text("response_format", "json");
        for &code in languages(language) {
            form = form.text("languages[]", code);
        }
        for &hint in hints {
            form = form.text("keywords[]", hint.to_owned());
        }
        if let Some(prompt) = prompt {
            form = form.text("prompt", prompt.to_owned());
        }
        let file = Part::bytes(recording.bytes.clone())
            .file_name(format!("dictation.{}", recording.format))
            .mime_str(&format!("audio/{}", recording.format))
            .expect("a valid MIME type");
        form.part("file", file)
    }

    fn send(&self, api_key: &str, form: Form, limit: Duration) -> Result<String, Failure> {
        let upload = http::client().post(Self::ENDPOINT).bearer_auth(api_key).multipart(form).timeout(limit);
        transcript(&http::send(upload)?)
    }
}

impl Recognizer for OpenAiTranscriber {
    fn recognize(&self, audio: &Audio, request: &RecognitionRequest<'_>) -> Result<String, RecognitionError> {
        let key = require_key(&self.api_key)?;
        if too_short(audio) {
            return Ok(String::new());
        }
        let recording = encode(audio, true);
        check_size(&recording)?;
        let hints = hints::select(request.hints);
        let prompt = request.app_name.map(|app| format!("Voice dictation typed into {app}."));
        log_upload("OpenAI", &self.model, audio, recording.bytes.len(), hints.len());
        let offered = !hints.is_empty() || prompt.is_some();
        let refusals_key = format!("openai/{}", self.model);
        let text = hints::send(&HINT_REFUSALS, &refusals_key, offered, |with_hints| {
            let (hints, prompt) = if with_hints { (&hints[..], prompt.as_deref()) } else { (&[][..], None) };
            self.send(key, self.form(&recording, request.language, hints, prompt), time_limit(audio))
        })?;
        Ok(text)
    }
}

/// The language spoken plus English, since dictation often mixes in English terms.
fn languages(language: Language) -> &'static [&'static str] {
    match language {
        Language::English => &["en"],
        Language::SimplifiedChinese => &["zh-cn", "en"],
        Language::TraditionalChinese => &["zh-tw", "en"],
        Language::Japanese => &["ja", "en"],
        Language::Korean => &["ko", "en"],
    }
}

#[cfg(test)]
mod tests {
    use std::io::Read;

    use super::*;

    fn recording() -> Encoded {
        Encoded { bytes: b"AUDIO".to_vec(), format: "flac" }
    }

    fn transcriber() -> OpenAiTranscriber {
        OpenAiTranscriber { api_key: "sk-test".into(), model: "gpt-transcribe".into() }
    }

    fn body(form: Form) -> String {
        let mut bytes = Vec::new();
        form.into_reader().read_to_end(&mut bytes).unwrap();
        String::from_utf8_lossy(&bytes).replace("\r\n", "\n")
    }

    fn field(name: &str, value: &str) -> String {
        format!("name=\"{name}\"\n\n{value}\n")
    }

    #[test]
    fn english_is_added_for_code_switching() {
        assert_eq!(languages(Language::SimplifiedChinese), ["zh-cn", "en"]);
        assert_eq!(languages(Language::TraditionalChinese), ["zh-tw", "en"]);
        assert_eq!(languages(Language::English), ["en"]);
    }

    #[test]
    fn the_upload_carries_model_languages_hints_prompt_and_file() {
        let form = transcriber().form(
            &recording(),
            Language::SimplifiedChinese,
            &["Redis"],
            Some("Voice dictation typed into Notes."),
        );
        let body = body(form);
        for expected in [
            field("model", "gpt-transcribe"),
            field("response_format", "json"),
            field("languages[]", "zh-cn"),
            field("languages[]", "en"),
            field("keywords[]", "Redis"),
            field("prompt", "Voice dictation typed into Notes."),
        ] {
            assert!(body.contains(&expected), "{expected:?} missing from {body}");
        }
        assert!(body.contains("filename=\"dictation.flac\"\nContent-Type: audio/flac\n\nAUDIO\n"));
        assert!(!body.contains("name=\"language\""), "the model takes languages[], not language");
    }

    #[test]
    fn without_hints_there_are_no_keywords_and_no_prompt() {
        let body = body(transcriber().form(&recording(), Language::English, &[], None));
        assert!(!body.contains("keywords[]") && !body.contains("name=\"prompt\""));
        assert!(body.contains(&field("languages[]", "en")));
    }

    #[test]
    fn an_openrouter_key_is_caught_before_anything_is_sent() {
        let check = OpenAiTranscriber { api_key: " sk-or-v1-abc\n".into(), ..transcriber() }.check_key();
        assert_eq!(check, Err("this is an OpenRouter key: choose OpenRouter".into()));
        assert_eq!(OpenAiTranscriber { api_key: String::new(), ..transcriber() }.check_key(), Err(NO_KEY.into()));
    }
}
