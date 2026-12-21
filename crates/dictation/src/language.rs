use serde::{Deserialize, Serialize};

/// The language the user speaks. With the Chinese options, mixed Chinese and English is expected.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Language {
    #[serde(rename = "en")]
    English,
    #[default]
    #[serde(rename = "zh-CN")]
    SimplifiedChinese,
    #[serde(rename = "zh-TW")]
    TraditionalChinese,
    #[serde(rename = "ja")]
    Japanese,
    #[serde(rename = "ko")]
    Korean,
}

impl Language {
    /// Two-letter ISO 639-1 code, the form most speech services take ("zh", "en").
    pub fn iso639(self) -> &'static str {
        match self {
            Self::English => "en",
            Self::SimplifiedChinese | Self::TraditionalChinese => "zh",
            Self::Japanese => "ja",
            Self::Korean => "ko",
        }
    }

    /// Language and region, the form system recognizers take ("zh-CN", "en-US").
    pub fn bcp47(self) -> &'static str {
        match self {
            Self::English => "en-US",
            Self::SimplifiedChinese => "zh-CN",
            Self::TraditionalChinese => "zh-TW",
            Self::Japanese => "ja-JP",
            Self::Korean => "ko-KR",
        }
    }

    pub fn is_chinese(self) -> bool {
        matches!(self, Self::SimplifiedChinese | Self::TraditionalChinese)
    }
}
