//! The speech models to suggest in Settings, as families: the newest of each is suggested from
//! the service's own list (see `crate::catalog`). Any other model id can be typed in.

use crate::catalog::Family;

/// Picked for mixed Chinese and English push-to-talk dictation; the first is the default. The
/// notes hold for every version and come from OpenRouter's descriptions, not our own benchmarks.
#[rustfmt::skip]
pub static OPENROUTER_FAMILIES: [Family; 6] = [
    Family::new("openai/gpt-transcribe", "Accurate, and takes the words on screen as hints."),
    Family::new("qwen/qwen*-asr-1.7b", "Chinese specialist, with many Chinese dialects."),
    Family::new("microsoft/mai-transcribe-*", "Multilingual, follows switches between languages."),
    Family::new("meta/muse-voice-transcribe-*", "Built for push-to-talk, with keyword and language biasing."),
    Family::new("mistralai/voxtral-small-transcribe-*", "Context biasing for domain vocabulary."),
    Family::new("openai/whisper-large-v*-turbo", "Fastest and cheapest; less accurate for Chinese."),
];

/// The model to use before OpenRouter's list has been read.
pub const OPENROUTER_FALLBACK: &str = "openai/gpt-transcribe";

#[rustfmt::skip]
pub static OPENAI_FAMILIES: [Family; 2] = [
    Family::new("gpt-transcribe", "OpenAI's current speech-to-text model; takes word hints and several languages."),
    Family::new("gpt-*-mini-transcribe", "Cheaper and a little less accurate."),
];

/// The model to use before OpenAI's list has been read.
pub const OPENAI_FALLBACK: &str = "gpt-transcribe";

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_fallbacks_are_the_first_families() {
        assert_eq!(OPENROUTER_FAMILIES[0].pattern, OPENROUTER_FALLBACK);
        assert_eq!(OPENAI_FAMILIES[0].pattern, OPENAI_FALLBACK);
        assert!(OPENROUTER_FAMILIES.iter().all(|family| family.pattern.contains('/')), "OpenRouter ids name the maker");
    }
}
