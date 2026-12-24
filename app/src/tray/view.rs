//! What the menu says, worked out from the settings and the history without touching the menu.

use dictation::Language;
use serde::{Deserialize, Serialize};

use super::words::Words;
use crate::settings::{AfterRecognition, Settings};
use crate::stores::HistoryItem;

/// So many of the latest dictations can be copied from the menu.
const RECENT: usize = 5;
/// The width of their lines, in Latin letters. A Chinese character is as wide as two.
const WIDTH: usize = 36;

/// What a click on a line does. Written as JSON, it is the line's id.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Action {
    CopyLast,
    /// A dictation in History, by its id.
    Copy(String),
    AllHistory,
    Dictate,
    /// What becomes of a dictation: typed as spoken, or cleaned up first.
    After(AfterRecognition),
    Speak(Language),
    /// A microphone by its name, or the system's default.
    ListenTo(Option<String>),
    Open,
    Settings,
    Quit,
}

impl Action {
    pub fn id(&self) -> String {
        serde_json::to_string(self).unwrap_or_default()
    }

    /// `None` for the lines of other menus.
    pub fn of(id: &str) -> Option<Self> {
        serde_json::from_str(id).ok()
    }
}

/// A line in one of the submenus.
#[derive(Clone, Debug, PartialEq)]
pub struct Line {
    pub action: Action,
    pub text: String,
}

/// The last thing said, kept in memory: History may be off.
#[derive(Clone)]
pub struct Said {
    pub id: String,
    pub text: String,
}

impl Said {
    /// `None` for one that failed, and for the walkthrough's sample, which was not said for real
    /// (`isPractice` in ui/main/state/dictation.ts).
    pub fn of(item: &HistoryItem) -> Option<Self> {
        let is_practice = item.original.is_some() && item.app.is_none();
        let counts = item.failed.is_none() && !is_practice && !item.text.trim().is_empty();
        counts.then(|| Self { id: item.id.clone(), text: item.text.clone() })
    }
}

/// The latest dictations, newest first.
pub fn recent(history: &[HistoryItem]) -> Vec<Line> {
    let said = history.iter().filter_map(Said::of).take(RECENT);
    said.map(|said| Line { action: Action::Copy(said.id), text: one_line(&said.text) }).collect()
}

/// A choice of two rather than one line to tick: "Clean up" alone reads like something done once.
pub fn after_speaking(words: &Words) -> Vec<Line> {
    [(AfterRecognition::AsSpoken, &words.as_spoken), (AfterRecognition::Dictate, &words.cleaned_up)]
        .map(|(after, text)| Line { action: Action::After(after), text: text.clone() })
        .into()
}

/// Each in its own language, as in ui/main/lib/options.ts.
pub fn languages() -> Vec<Line> {
    [
        (Language::SimplifiedChinese, "简体中文"),
        (Language::TraditionalChinese, "繁體中文"),
        (Language::English, "English"),
        (Language::Japanese, "日本語"),
        (Language::Korean, "한국어"),
    ]
    .map(|(language, name)| Line { action: Action::Speak(language), text: name.into() })
    .into()
}

/// The system's default, those there are, and the chosen one even when it is unplugged.
pub fn microphones(connected: &[String], settings: &Settings, words: &Words) -> Vec<Line> {
    let line = |name: Option<&String>, text: &str| Line { action: Action::ListenTo(name.cloned()), text: plain(text) };
    let mut lines = vec![line(None, &words.system_default)];
    lines.extend(connected.iter().map(|name| line(Some(name), name)));
    if let Some(chosen) = settings.input_device.as_ref().filter(|chosen| !connected.contains(chosen)) {
        lines.push(line(Some(chosen), &words.not_connected.replace("{name}", chosen)));
    }
    lines
}

/// The start of a text, on one line.
fn one_line(text: &str) -> String {
    let mut room = WIDTH;
    let mut line = String::new();
    for c in text.split_whitespace().collect::<Vec<_>>().join(" ").chars() {
        let width = if c.is_ascii() { 1 } else { 2 };
        if width > room {
            line.truncate(line.trim_end().len());
            line.push('…');
            break;
        }
        room -= width;
        line.push(c);
    }
    plain(&line)
}

/// Menus take a single `&` for the mark of a shortcut letter.
fn plain(text: &str) -> String {
    text.replace('&', "&&")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn item(id: &str, text: &str) -> HistoryItem {
        serde_json::from_value(serde_json::json!({ "id": id, "at": 0, "text": text, "seconds": 1.0, "app": "Notes" }))
            .unwrap()
    }

    #[test]
    fn a_line_is_known_by_its_id() {
        let actions = [
            Action::CopyLast,
            Action::Copy("1766500000-3".into()),
            Action::After(AfterRecognition::Dictate),
            Action::Speak(Language::TraditionalChinese),
            Action::ListenTo(None),
            Action::ListenTo(Some("AirPods \"Pro\" — 王".into())),
            Action::Quit,
        ];
        for action in actions {
            assert_eq!(Action::of(&action.id()), Some(action));
        }
        assert_eq!(Action::of("com.example.other-menu"), None);
    }

    #[test]
    fn the_latest_five_can_be_copied_without_failures_and_practice() {
        let failed = HistoryItem {
            failed: serde_json::from_str(r#"{"cause": "network", "detail": ""}"#).unwrap(),
            ..item("failed", "")
        };
        let practice = HistoryItem { original: Some("sample".into()), app: None, ..item("practice", "politer") };
        let mut history = vec![failed, practice];
        history.extend((0..7).map(|n| item(&n.to_string(), &format!("text {n}"))));
        let lines = recent(&history);
        assert_eq!(
            lines.iter().map(|line| line.text.as_str()).collect::<Vec<_>>(),
            ["text 0", "text 1", "text 2", "text 3", "text 4"]
        );
        assert_eq!(lines[1].action, Action::Copy("1".into()));
        // a rewrite in another app counts, with the text it made
        assert!(Said::of(&HistoryItem { original: Some("before".into()), ..item("rewrite", "after") }).is_some());
    }

    #[test]
    fn a_long_text_is_cut_to_one_line() {
        assert_eq!(one_line("Q&A\n at  noon"), "Q&&A at noon");
        assert_eq!(one_line(&"长".repeat(18)), "长".repeat(18));
        assert_eq!(one_line(&"长".repeat(19)), format!("{}…", "长".repeat(18)));
        assert_eq!(one_line(&"four ".repeat(20)), "four four four four four four four f…");
    }

    #[test]
    fn a_microphone_that_is_unplugged_stays_listed() {
        let connected = ["MacBook Pro Microphone".to_owned()];
        let texts = |settings: &Settings| -> Vec<String> {
            microphones(&connected, settings, &Words::default()).into_iter().map(|line| line.text).collect()
        };
        assert_eq!(texts(&Settings::default()), ["System default", "MacBook Pro Microphone"]);
        let chosen = |name: &str| Settings { input_device: Some(name.into()), ..Settings::default() };
        assert_eq!(texts(&chosen("MacBook Pro Microphone")), ["System default", "MacBook Pro Microphone"]);
        assert_eq!(texts(&chosen("AirPods")), ["System default", "MacBook Pro Microphone", "AirPods (not connected)"]);
    }
}
