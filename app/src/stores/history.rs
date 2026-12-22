use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use speech::Audio;

use super::recordings::Recordings;
use crate::files;
use crate::session::{Take, Why};

/// Older dictations are dropped past this many.
const LIMIT: usize = 1_000;

/// One finished dictation. Field names match `HistoryItem` in ui/shared/api.ts.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct HistoryItem {
    pub id: String,
    /// Unix time in milliseconds.
    pub at: u64,
    pub text: String,
    /// What recognition produced, when the language model changed it.
    pub recognized: Option<String>,
    /// The selected text that `text` replaced; `recognized` is then what the user said to do.
    pub original: Option<String>,
    pub app: Option<String>,
    pub seconds: f32,
    /// Why recognition failed; `text` is then empty and the recording is kept.
    pub failed: Option<Why>,
}

impl HistoryItem {
    /// The item of `take`, still without its text.
    pub fn of(take: &Take, failed: Option<Why>) -> Self {
        Self {
            id: take.id.clone(),
            at: take.at,
            text: String::new(),
            recognized: None,
            original: None,
            app: take.app_name().map(str::to_owned),
            seconds: take.audio.seconds(),
            failed,
        }
    }
}

/// Newest first.
pub struct History {
    path: PathBuf,
    items: Vec<HistoryItem>,
    recordings: Recordings,
}

impl History {
    pub fn load(dir: &Path) -> Self {
        let path = dir.join("history.json");
        let read = files::read_json::<Vec<HistoryItem>>(&path);
        let recordings = Recordings::at(&dir.join("recordings"));
        // With the list unreadable there is no telling which recordings are still wanted.
        if let Ok(items) = &read {
            let failed = items.iter().flatten().filter(|item| item.failed.is_some());
            recordings.keep_only(&failed.map(|item| item.id.as_str()).collect());
        }
        Self { path, items: read.ok().flatten().unwrap_or_default(), recordings }
    }

    pub fn items(&self) -> &[HistoryItem] {
        &self.items
    }

    /// Adds a finished dictation, in place of its failed attempt if there was one.
    pub fn add(&mut self, item: HistoryItem) {
        self.recordings.delete(&item.id);
        self.put(item);
    }

    /// Adds a dictation whose recognition failed, with its recording. False if the recording
    /// could not be saved: then there is nothing to try again with, and no item.
    /// One recognized meanwhile, by another try, stays as it is.
    pub fn add_failed(&mut self, item: HistoryItem, audio: &Audio) -> bool {
        if self.items.iter().any(|other| other.id == item.id && other.failed.is_none()) {
            return true;
        }
        let saved = self.recordings.save(&item.id, audio);
        if saved {
            self.put(item);
        }
        saved
    }

    pub fn get(&self, id: &str) -> Option<&HistoryItem> {
        self.items.iter().find(|item| item.id == id)
    }

    /// A failed dictation and its recording.
    pub fn failed(&self, id: &str) -> Option<(HistoryItem, Audio)> {
        let item = self.items.iter().find(|item| item.id == id && item.failed.is_some())?;
        Some((item.clone(), self.recordings.load(id)?))
    }

    pub fn remove(&mut self, id: &str) {
        self.recordings.delete(id);
        self.items.retain(|item| item.id != id);
        self.save();
    }

    pub fn clear(&mut self) {
        self.items.drain(..).for_each(|item| self.recordings.delete(&item.id));
        self.save();
    }

    fn put(&mut self, item: HistoryItem) {
        match self.items.iter_mut().find(|other| other.id == item.id) {
            Some(before) => *before = item,
            None => self.items.insert(0, item),
        }
        for old in self.items.drain(LIMIT.min(self.items.len())..) {
            self.recordings.delete(&old.id);
        }
        self.save();
    }

    fn save(&self) {
        if let Err(error) = files::write_json(&self.path, &self.items) {
            log::warn!("history not saved: {error}");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn item(id: &str, failed: bool) -> HistoryItem {
        let why = || serde_json::from_str(r#"{"cause": "network", "detail": "network error"}"#).unwrap();
        HistoryItem {
            id: id.into(),
            at: 0,
            text: if failed { String::new() } else { format!("text of {id}") },
            recognized: None,
            original: None,
            app: None,
            seconds: 1.0,
            failed: failed.then(why),
        }
    }

    fn folder(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("dao-history-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        dir
    }

    #[test]
    fn a_failed_dictation_keeps_its_recording_until_it_is_recognized() {
        let dir = folder("retry");
        let audio = Audio::new(vec![0.5; 1_600]);
        let mut history = History::load(&dir);
        assert!(history.add_failed(item("a", true), &audio));
        history.add(item("b", false));

        // after a restart
        let mut history = History::load(&dir);
        let (failed, kept) = history.failed("a").unwrap();
        assert_eq!((failed.id.as_str(), kept.samples().len()), ("a", 1_600));
        assert!(history.failed("b").is_none());

        history.add(item("a", false));
        let ids: Vec<&str> = history.items().iter().map(|item| item.id.as_str()).collect();
        assert_eq!(ids, ["b", "a"], "it stays where it was");
        assert!(history.failed("a").is_none() && !dir.join("recordings/a.wav").exists());
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn a_second_try_that_fails_does_not_undo_the_first() {
        let dir = folder("twice");
        let mut history = History::load(&dir);
        history.add(item("a", false));
        assert!(history.add_failed(item("a", true), &Audio::new(vec![0.5; 1_600])));
        assert_eq!(history.get("a").unwrap().text, "text of a");
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn recordings_go_with_their_items() {
        let dir = folder("delete");
        let audio = Audio::new(vec![0.5; 1_600]);
        let mut history = History::load(&dir);
        for id in ["a", "b"] {
            history.add_failed(item(id, true), &audio);
        }
        let file = |id: &str| dir.join(format!("recordings/{id}.wav"));
        history.remove("a");
        assert!(!file("a").exists() && file("b").exists());
        history.clear();
        assert!(!file("b").exists());

        std::fs::write(file("left-behind"), b"RIFF").unwrap();
        History::load(&dir);
        assert!(!file("left-behind").exists());
    }

    #[test]
    fn a_damaged_list_is_set_aside_and_takes_no_recording_with_it() {
        let dir = folder("damaged");
        let mut history = History::load(&dir);
        history.add_failed(item("a", true), &Audio::new(vec![0.5; 1_600]));
        let list = dir.join("history.json");
        let whole = std::fs::read(&list).unwrap();
        std::fs::write(&list, &whole[..whole.len() - 3]).unwrap();

        let mut history = History::load(&dir);
        assert!(history.items().is_empty());
        history.add(item("b", false));
        assert!(dir.join("recordings/a.wav").exists());
        assert_eq!(std::fs::read(dir.join("history.json.damaged")).unwrap().len(), whole.len() - 3);
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn history_from_earlier_versions_is_read() {
        let old = r#"[{"id": "a", "at": 1, "text": "hi", "recognized": null, "app": "Notes", "seconds": 1.5}]"#;
        let items: Vec<HistoryItem> = serde_json::from_str(old).unwrap();
        assert!(items[0].failed.is_none() && items[0].original.is_none());
    }
}
