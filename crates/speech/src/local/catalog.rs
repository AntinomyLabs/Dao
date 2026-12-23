/// A model that can be downloaded and run on this computer.
#[derive(Debug)]
pub struct Model {
    pub id: &'static str,
    pub name: &'static str,
    pub languages: &'static str,
    /// One line on when to pick it.
    pub note: &'static str,
    pub file: &'static str,
    pub url: &'static str,
    pub bytes: u64,
    /// SHA-256 of the file, checked after download.
    pub sha256: &'static str,
}

impl Model {
    pub fn size_mb(&self) -> u64 {
        self.bytes.div_ceil(1_000_000)
    }
}

pub const DEFAULT_MODEL: &str = "sensevoice-small";

/// The models offered, best first for mixed Chinese and English. Quantizations are chosen
/// for speed with no audible loss in accuracy for dictation.
pub const MODELS: &[Model] = &[
    Model {
        id: "sensevoice-small",
        name: "SenseVoice Small",
        languages: "中文 · English · 日本語 · 한국어 · 粵語",
        note: "Fastest, small, very good with mixed Chinese and English. Check the model's license before commercial use.",
        file: "SenseVoiceSmall-Q8_0.gguf",
        url: "https://huggingface.co/handy-computer/SenseVoiceSmall-gguf/resolve/main/SenseVoiceSmall-Q8_0.gguf",
        bytes: 252_684_608,
        sha256: "6c759ee4c9748c9b3f7a5a60ca74f0f7e685fb9d45d1378fce7cfd62f59adf29",
    },
    Model {
        id: "qwen3-asr-0.6b",
        name: "Qwen3-ASR 0.6B",
        languages: "30 languages · 22 Chinese dialects",
        note: "More accurate on long or difficult speech, slower. Apache-2.0.",
        file: "Qwen3-ASR-0.6B-Q5_K_M.gguf",
        url: "https://huggingface.co/handy-computer/Qwen3-ASR-0.6B-gguf/resolve/main/Qwen3-ASR-0.6B-Q5_K_M.gguf",
        bytes: 645_356_192,
        sha256: "062a7bcb18675c2fe5ffd0e8b354eac6a1ceada9b2af9ef7168746ae16b54358",
    },
    Model {
        id: "qwen3-asr-1.7b",
        name: "Qwen3-ASR 1.7B",
        languages: "30 languages · 22 Chinese dialects",
        note: "More accurate than 0.6B, but over twice the size, slower, and takes more memory. Apache-2.0.",
        file: "Qwen3-ASR-1.7B-Q5_K_M.gguf",
        url: "https://huggingface.co/handy-computer/Qwen3-ASR-1.7B-gguf/resolve/main/Qwen3-ASR-1.7B-Q5_K_M.gguf",
        bytes: 1_517_290_464,
        sha256: "034c557fe92ff8fcd9a9c041cbdaad347be0a86a58d3a348f63cf3f0180879d0",
    },
    Model {
        id: "moss-transcribe-diarize-0.9b",
        name: "MOSS-Transcribe-Diarize 0.9B",
        languages: "中文 · English",
        note: "Made for long recordings with several speakers; only the words are kept, not who said them. Apache-2.0.",
        file: "MOSS-Transcribe-Diarize-Q5_K_M.gguf",
        url: "https://huggingface.co/handy-computer/moss-transcribe-diarize-gguf/resolve/main/MOSS-Transcribe-Diarize-Q5_K_M.gguf",
        bytes: 700_314_304,
        sha256: "1f492eaf6ab449dfa44726b072bef0268f2c0b71055576ef53c2f91bd9d47df2",
    },
    Model {
        id: "whisper-large-v3-turbo",
        name: "Whisper Large v3 Turbo",
        languages: "99 languages",
        note: "For languages the others lack. MIT.",
        file: "whisper-large-v3-turbo-Q5_K_M.gguf",
        url: "https://huggingface.co/handy-computer/whisper-large-v3-turbo-gguf/resolve/main/whisper-large-v3-turbo-Q5_K_M.gguf",
        bytes: 619_628_096,
        sha256: "06fc9923c09fb3ae878ea12c34d1be3ed18fad039ab14b4b045c7b6c40af56b2",
    },
];

pub fn find(id: &str) -> Option<&'static Model> {
    MODELS.iter().find(|model| model.id == id)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ids_are_unique_and_the_default_exists() {
        assert!(find(DEFAULT_MODEL).is_some());
        for (i, model) in MODELS.iter().enumerate() {
            assert!(MODELS[i + 1..].iter().all(|other| other.id != model.id));
            assert_eq!(model.sha256.len(), 64);
            assert!(model.url.ends_with(model.file));
        }
    }
}
