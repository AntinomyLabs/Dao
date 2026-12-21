//! The apps dictated into whose windows cannot be read the moment they are asked (see
//! `platform::focus::slow_apps`), kept so that they are ready before the first dictation of the
//! next launch. Only their ids, and only while History is on.

use std::path::{Path, PathBuf};

use crate::files;

pub struct SlowApps {
    path: PathBuf,
    ids: Vec<String>,
}

impl SlowApps {
    pub fn load(dir: &Path) -> Self {
        let path = dir.join("slow-apps.json");
        Self { ids: files::read_json(&path).ok().flatten().unwrap_or_default(), path }
    }

    pub fn ids(&self) -> Vec<String> {
        self.ids.clone()
    }

    /// Saves the list if it changed.
    pub fn keep(&mut self, ids: Vec<String>) {
        if ids == self.ids {
            return;
        }
        self.ids = ids;
        if let Err(error) = files::write_json(&self.path, &self.ids) {
            log::warn!("slow apps not saved: {error}");
        }
    }
}
