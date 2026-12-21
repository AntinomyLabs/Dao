//! Small JSON files in the app's folders, written so a crash never leaves half a file.

use std::fs;
use std::io::{self, Write};
use std::path::Path;
use std::sync::{Mutex, MutexGuard, PoisonError};

use serde::Serialize;
use serde::de::DeserializeOwned;

/// The file is there but makes no sense. It was set aside, see [`damaged`].
#[derive(Debug)]
pub struct Damaged;

/// What the file holds; `None` when there is none yet. A file that cannot be read is renamed to
/// "….damaged", so the next save does not write over what may still be saved from it.
pub fn read_json<T: DeserializeOwned>(path: &Path) -> Result<Option<T>, Damaged> {
    let bytes = match fs::read(path) {
        Ok(bytes) => bytes,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(None),
        Err(error) => {
            log::warn!("{} could not be read: {error}", path.display());
            return Err(Damaged);
        }
    };
    serde_json::from_slice(&bytes).map(Some).map_err(|error| {
        log::warn!("{} is unreadable ({error}); set aside", path.display());
        let aside = path.with_extension("json.damaged");
        if fs::rename(path, &aside).is_ok()
            && let Some(name) = aside.file_name()
        {
            lock().push(name.to_string_lossy().into_owned());
        }
        Damaged
    })
}

/// The files set aside in this run, for the main window to tell the user about.
pub fn damaged() -> Vec<String> {
    lock().clone()
}

fn lock() -> MutexGuard<'static, Vec<String>> {
    static DAMAGED: Mutex<Vec<String>> = Mutex::new(Vec::new());
    DAMAGED.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Writes next to the target and renames over it: the rename is atomic on every system. The
/// content is on the disk before that, so a power cut leaves the old file or the new one.
pub fn write_json<T: Serialize>(path: &Path, value: &T) -> io::Result<()> {
    if let Some(dir) = path.parent() {
        fs::create_dir_all(dir)?;
    }
    let partial = path.with_extension("json.part");
    let mut file = fs::File::create(&partial)?;
    file.write_all(&serde_json::to_vec_pretty(value)?)?;
    file.sync_all()?;
    fs::rename(&partial, path)
}
