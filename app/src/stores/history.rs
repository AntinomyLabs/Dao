use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::files;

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
    pub app: Option<String>,
    pub seconds: f32,
}

/// Newest first.
pub struct History {
    path: PathBuf,
    items: Vec<HistoryItem>,
}

impl History {
    pub fn load(dir: &Path) -> Self {
        let path = dir.join("history.json");
        let items = files::read_json(&path).unwrap_or_default();
        Self { path, items }
    }

    pub fn items(&self) -> &[HistoryItem] {
        &self.items
    }

    pub fn add(&mut self, item: HistoryItem) {
        self.items.insert(0, item);
        self.items.truncate(LIMIT);
        self.save();
    }

    pub fn remove(&mut self, id: &str) {
        self.items.retain(|item| item.id != id);
        self.save();
    }

    pub fn clear(&mut self) {
        self.items.clear();
        self.save();
    }

    fn save(&self) {
        if let Err(error) = files::write_json(&self.path, &self.items) {
            log::warn!("history not saved: {error}");
        }
    }
}
