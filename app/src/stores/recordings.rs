//! The recordings of dictations whose recognition failed, one WAV file each, named by their
//! History item. A recording goes when it is recognized after all or its item is deleted.

use std::collections::HashSet;
use std::fs;
use std::path::{Path, PathBuf};

use speech::Audio;

pub struct Recordings {
    dir: PathBuf,
}

impl Recordings {
    /// Deletes files that belong to none of `ids`, left behind by a crash.
    pub fn open(dir: &Path, ids: &HashSet<&str>) -> Self {
        for entry in fs::read_dir(dir).into_iter().flatten().flatten() {
            let path = entry.path();
            let is_wav = path.extension().is_some_and(|extension| extension == "wav");
            if is_wav && !path.file_stem().and_then(|id| id.to_str()).is_some_and(|id| ids.contains(id)) {
                let _ = fs::remove_file(path);
            }
        }
        Self { dir: dir.to_owned() }
    }

    pub fn save(&self, id: &str, audio: &Audio) -> bool {
        let saved = fs::create_dir_all(&self.dir).and_then(|()| fs::write(self.path(id), audio.to_wav()));
        if let Err(error) = &saved {
            log::warn!("recording not saved: {error}");
        }
        saved.is_ok()
    }

    pub fn load(&self, id: &str) -> Option<Audio> {
        Audio::from_wav(&fs::read(self.path(id)).ok()?)
    }

    pub fn delete(&self, id: &str) {
        let _ = fs::remove_file(self.path(id));
    }

    fn path(&self, id: &str) -> PathBuf {
        self.dir.join(format!("{id}.wav"))
    }
}
