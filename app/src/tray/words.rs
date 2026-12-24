use serde::Deserialize;

/// The words of the menu, in the interface language (`tray` in ui/shared/messages). The capsule's
/// page sends them, being the one that is always there, so the languages are kept in one place.
#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Words {
    pub copy_last: String,
    pub recent: String,
    pub all_history: String,
    pub start: String,
    pub finish: String,
    /// The title of the choice between the next two.
    pub after: String,
    pub as_spoken: String,
    pub cleaned_up: String,
    pub language: String,
    pub microphone: String,
    pub system_default: String,
    /// With `{name}` where the microphone's name goes.
    pub not_connected: String,
    pub open: String,
    pub settings: String,
    pub quit: String,
    pub listening: String,
}

/// Until the page has loaded, or if it never does.
impl Default for Words {
    fn default() -> Self {
        Self {
            copy_last: "Copy last dictation".into(),
            recent: "Recent dictations".into(),
            all_history: "All history…".into(),
            start: "Start dictating".into(),
            finish: "Stop and write it down".into(),
            after: "After you speak".into(),
            as_spoken: "As spoken".into(),
            cleaned_up: "Dictate".into(),
            language: "You speak".into(),
            microphone: "Microphone".into(),
            system_default: "System default".into(),
            not_connected: "{name} (not connected)".into(),
            open: "Open 道".into(),
            settings: "Settings…".into(),
            quit: "Quit 道".into(),
            listening: "道 · Listening".into(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn until_the_page_is_there_the_words_are_its_english_ones() {
        let page = include_str!("../../../ui/shared/messages/en.ts");
        let tray = &page[page.find("tray: {").expect("the tray's words")..];
        let written = |name: &str| {
            let start = tray.find(&format!("\n    {name}: '")).unwrap_or_else(|| panic!("no {name}")) + name.len() + 8;
            tray[start..].split('\'').next().unwrap().to_owned()
        };
        let words = Words::default();
        for (name, word) in [
            ("copyLast", words.copy_last),
            ("recent", words.recent),
            ("allHistory", words.all_history),
            ("start", words.start),
            ("finish", words.finish),
            ("after", words.after),
            ("asSpoken", words.as_spoken),
            ("cleanedUp", words.cleaned_up),
            ("language", words.language),
            ("microphone", words.microphone),
            ("systemDefault", words.system_default),
            ("notConnected", words.not_connected),
            ("open", words.open),
            ("settings", words.settings),
            ("quit", words.quit),
            ("listening", words.listening),
        ] {
            assert_eq!(written(name), word, "{name}");
        }
    }
}
