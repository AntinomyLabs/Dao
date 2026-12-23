//! Small files in the app's folders, written so a crash never leaves half a file and, on Unix, so
//! that no other user of the computer can read them.

use std::fs::{self, DirBuilder, OpenOptions};
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::sync::{Mutex, MutexGuard, PoisonError};

use serde::Serialize;
use serde::de::DeserializeOwned;

/// The file is there but makes no sense, or cannot be read. It was set aside, see [`damaged`].
#[derive(Debug)]
pub struct Damaged;

/// What became of the damaged files of this run.
#[derive(Default)]
struct Found {
    /// The names they have now.
    set_aside: Vec<String>,
    /// Those that could not be renamed: not to be written over.
    left: Vec<PathBuf>,
}

/// What the file holds; `None` when there is none yet. A file that cannot be read is renamed to
/// "….damaged", so the next save does not write over what may still be saved from it. If even that
/// fails, it is not written at all in this run.
pub fn read_json<T: DeserializeOwned>(path: &Path) -> Result<Option<T>, Damaged> {
    let why = match fs::read(path) {
        Ok(bytes) => match serde_json::from_slice(&bytes) {
            Ok(value) => return Ok(Some(value)),
            // not in the error's own words, which may quote the file
            Err(error) => format!("{:?} error in line {}", error.classify(), error.line()),
        },
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(None),
        Err(error) => error.to_string(),
    };
    set_aside(path, &why);
    Err(Damaged)
}

fn set_aside(path: &Path, why: &str) {
    // one set aside earlier may still hold something too
    let mut aside = path.with_extension("json.damaged");
    let mut number = 1;
    while fs::symlink_metadata(&aside).is_ok() {
        number += 1;
        aside = path.with_extension(format!("json.damaged{number}"));
    }
    match fs::rename(path, &aside) {
        Ok(()) => {
            log::warn!("{} is unreadable ({why}); set aside", path.display());
            lock().set_aside.extend(aside.file_name().map(|name| name.to_string_lossy().into_owned()));
        }
        Err(error) => {
            log::warn!("{} is unreadable ({why}) and stays as it is: {error}", path.display());
            lock().left.push(path.to_owned());
        }
    }
}

/// The files set aside in this run, for the main window to tell the user about.
pub fn damaged() -> Vec<String> {
    lock().set_aside.clone()
}

/// Everything that was ever set aside in place of `path` and is still there.
pub fn damaged_copies(path: &Path) -> Vec<PathBuf> {
    let name = path.file_name().unwrap_or_default().to_string_lossy();
    let start = format!("{name}.damaged");
    let entries = path.parent().and_then(|dir| fs::read_dir(dir).ok()).into_iter().flatten().flatten();
    entries.filter(|entry| entry.file_name().to_string_lossy().starts_with(&start)).map(|entry| entry.path()).collect()
}

fn lock() -> MutexGuard<'static, Found> {
    static FOUND: Mutex<Found> = Mutex::new(Found { set_aside: Vec::new(), left: Vec::new() });
    FOUND.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Saves `value` in place of what [`read_json`] read.
pub fn write_json<T: Serialize>(path: &Path, value: &T) -> io::Result<()> {
    if lock().left.iter().any(|left| left == path) {
        return Err(io::Error::other("the file there could not be read, and is not written over"));
    }
    write(path, &serde_json::to_vec_pretty(value)?)
}

/// Writes next to the target and renames over it: the rename is atomic on every system. The
/// content is on the disk before that, so a power cut leaves the old file or the new one.
pub fn write(path: &Path, content: &[u8]) -> io::Result<()> {
    if let Some(dir) = path.parent() {
        create_dir(dir)?;
    }
    let mut partial = path.as_os_str().to_owned();
    partial.push(".part");
    // One left behind by a crash would keep the rights it had.
    if let Err(error) = fs::remove_file(&partial)
        && error.kind() != io::ErrorKind::NotFound
    {
        return Err(error);
    }
    let mut options = OpenOptions::new();
    options.write(true).create_new(true);
    #[cfg(unix)]
    std::os::unix::fs::OpenOptionsExt::mode(&mut options, 0o600);
    let mut file = options.open(&partial)?;
    file.write_all(content)?;
    file.sync_all()?;
    fs::rename(&partial, path)
}

fn create_dir(dir: &Path) -> io::Result<()> {
    let mut builder = DirBuilder::new();
    builder.recursive(true);
    #[cfg(unix)]
    std::os::unix::fs::DirBuilderExt::mode(&mut builder, 0o700);
    builder.create(dir)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn folder(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("dao-files-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn read(path: &Path) -> Result<Option<Vec<u32>>, Damaged> {
        read_json(path)
    }

    #[test]
    fn a_second_damaged_file_does_not_take_the_place_of_the_first() {
        let dir = folder("twice");
        let path = dir.join("list.json");
        assert!(read(&path).unwrap().is_none() && damaged_copies(&path).is_empty());
        for content in ["[1", "[2"] {
            fs::write(&path, content).unwrap();
            assert!(read(&path).is_err());
        }
        assert_eq!(fs::read(dir.join("list.json.damaged")).unwrap(), b"[1");
        assert_eq!(fs::read(dir.join("list.json.damaged2")).unwrap(), b"[2");
        assert_eq!(damaged_copies(&path).len(), 2);
        write_json(&path, &[3]).unwrap();
        assert_eq!(read(&path).unwrap(), Some(vec![3]));
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn a_file_that_cannot_be_read_at_all_is_set_aside_too() {
        let dir = folder("unreadable");
        let path = dir.join("list.json");
        // reading a folder fails for everyone, whatever rights the test runs with
        fs::create_dir(&path).unwrap();
        assert!(read(&path).is_err());
        assert!(dir.join("list.json.damaged").is_dir() && !path.exists());
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    #[cfg(unix)]
    fn a_file_that_cannot_be_set_aside_is_not_written_over() {
        use std::os::unix::fs::PermissionsExt;
        let dir = folder("stuck");
        let path = dir.join("list.json");
        fs::write(&path, "[1").unwrap();
        let allow = |mode| fs::set_permissions(&dir, fs::Permissions::from_mode(mode)).unwrap();
        allow(0o500);
        let is_root = fs::write(dir.join("probe"), "").is_ok();
        assert!(read(&path).is_err());
        allow(0o700);
        if !is_root {
            assert!(write_json(&path, &[2]).is_err());
            assert_eq!(fs::read(&path).unwrap(), b"[1");
        }
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    #[cfg(unix)]
    fn only_the_user_can_read_what_is_written() {
        use std::os::unix::fs::PermissionsExt;
        let dir = folder("rights");
        let path = dir.join("new/list.json");
        let rights = |path: &Path| fs::metadata(path).unwrap().permissions().mode() & 0o777;
        write_json(&path, &[1]).unwrap();
        assert_eq!((rights(path.parent().unwrap()), rights(&path)), (0o700, 0o600));

        // from an earlier version, and with the rest of a crash next to it
        for name in ["list.json", "list.json.part"] {
            let old = dir.join("new").join(name);
            fs::write(&old, "[]").unwrap();
            fs::set_permissions(&old, fs::Permissions::from_mode(0o644)).unwrap();
        }
        write_json(&path, &[2]).unwrap();
        assert_eq!(rights(&path), 0o600);
        fs::remove_dir_all(dir).unwrap();
    }
}
