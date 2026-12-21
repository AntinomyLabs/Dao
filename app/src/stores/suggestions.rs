//! Words the user corrected by hand after a dictation, waiting on the Dictionary page to be
//! taken or dismissed. A dismissed pair is remembered so it is not offered again.

use std::path::{Path, PathBuf};

use dictation::learning::Correction;
use serde::{Deserialize, Serialize};

use crate::files;

/// The most pairs kept; the oldest go first.
const LIMIT: usize = 100;

/// Field names match `Suggestion` in ui/shared/api.ts.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Suggestion {
    pub id: String,
    pub heard: String,
    pub written: String,
    /// How many times the user made this correction.
    pub times: u32,
    #[serde(default)]
    pub dismissed: bool,
}

pub struct Suggestions {
    path: PathBuf,
    items: Vec<Suggestion>,
}

impl Suggestions {
    pub fn load(dir: &Path) -> Self {
        let path = dir.join("suggestions.json");
        let items = files::read_json(&path).ok().flatten().unwrap_or_default();
        Self { path, items }
    }

    /// The pairs waiting for an answer, newest first.
    pub fn pending(&self) -> Vec<Suggestion> {
        self.items.iter().rev().filter(|item| !item.dismissed).cloned().collect()
    }

    /// Counts each correction, adding the new ones. Says whether a pending pair changed. Without
    /// `keep` (History is off) they are offered until 道 quits and never written down.
    pub fn add(&mut self, found: &[Correction], keep: bool) -> bool {
        let mut changed = false;
        for correction in found {
            let same = |item: &Suggestion| {
                item.written == correction.written && item.heard.eq_ignore_ascii_case(&correction.heard)
            };
            match self.items.iter_mut().find(|item| same(item)) {
                Some(item) => {
                    item.times += 1;
                    changed |= !item.dismissed;
                }
                None => {
                    self.items.push(Suggestion {
                        id: uuid::Uuid::new_v4().to_string(),
                        heard: correction.heard.clone(),
                        written: correction.written.clone(),
                        times: 1,
                        dismissed: false,
                    });
                    changed = true;
                }
            }
        }
        let extra = self.items.len().saturating_sub(LIMIT);
        self.items.drain(..extra);
        if keep {
            self.save();
        }
        changed
    }

    /// Removes a pair to put it in the dictionary.
    pub fn take(&mut self, id: &str) -> Option<Suggestion> {
        let index = self.items.iter().position(|item| item.id == id)?;
        let taken = self.items.remove(index);
        self.save();
        Some(taken)
    }

    pub fn dismiss(&mut self, id: &str) {
        if let Some(item) = self.items.iter_mut().find(|item| item.id == id) {
            item.dismissed = true;
            self.save();
        }
    }

    fn save(&self) {
        if let Err(error) = files::write_json(&self.path, &self.items) {
            log::warn!("suggestions not saved: {error}");
        }
    }
}
