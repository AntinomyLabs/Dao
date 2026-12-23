//! The note of what is muted: a file with the output's name, there only while the sound is off.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};

const FILE: &str = "muted-output";

pub(super) struct Note(PathBuf);

impl Note {
    pub fn in_dir(dir: &Path) -> Note {
        Note(dir.join(FILE))
    }

    pub fn write(&self, name: &str) {
        let dir = self.0.parent().map_or(Ok(()), fs::create_dir_all);
        if let Err(error) = dir.and_then(|()| fs::write(&self.0, name)) {
            log::warn!("what is muted could not be noted: {error}");
        }
    }

    /// What it says. It is gone after that, so nothing is ever undone twice.
    pub fn take(&self) -> Option<String> {
        let name = fs::read_to_string(&self.0);
        match fs::remove_file(&self.0) {
            Ok(()) => {}
            Err(error) if error.kind() == io::ErrorKind::NotFound => return None,
            Err(error) => {
                // Left there, it would turn on what the user mutes later.
                log::warn!("the note of what was muted stays: {error}");
                return None;
            }
        }
        name.ok().filter(|name| !name.is_empty())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_note_waits_for_the_next_run_and_is_read_once() {
        let dir = std::env::temp_dir().join(format!("dao-quiet-test-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        assert_eq!(Note::in_dir(&dir).take(), None, "nothing was muted");

        // the folder may not be there yet
        Note::in_dir(&dir).write("BuiltInSpeakerDevice");
        let next_run = Note::in_dir(&dir);
        assert_eq!(next_run.take().as_deref(), Some("BuiltInSpeakerDevice"));
        assert_eq!(next_run.take(), None);
        assert_eq!(fs::read_dir(&dir).unwrap().count(), 0);
        fs::remove_dir_all(&dir).unwrap();
    }
}
