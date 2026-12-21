use std::fs::{self, File};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::time::{Duration, Instant};

use sha2::{Digest, Sha256};

use super::Model;

/// How often progress is reported.
const PROGRESS_INTERVAL: Duration = Duration::from_millis(150);

#[derive(Debug, thiserror::Error)]
pub enum DownloadError {
    #[error("download failed: {0}")]
    Network(String),
    #[error("could not save the model: {0}")]
    Disk(#[from] std::io::Error),
    #[error("the download was damaged; try again")]
    Checksum,
    #[error("cancelled")]
    Cancelled,
}

/// Where the model lives once installed, if it is.
pub fn installed_path(model: &Model, dir: &Path) -> Option<PathBuf> {
    let path = dir.join(model.file);
    path.is_file().then_some(path)
}

/// Downloads `model` into `dir`, checking its SHA-256 as it streams to disk. Writes to a
/// `.part` file and renames it only when complete and verified, so a half download is never
/// mistaken for a model. `on_progress(received, total)` is called a few times a second.
pub fn download(
    model: &Model,
    dir: &Path,
    cancel: &AtomicBool,
    on_progress: impl FnMut(u64, u64),
) -> Result<PathBuf, DownloadError> {
    fs::create_dir_all(dir)?;
    // a name of its own: one that was cancelled may still be on its way out
    static ATTEMPT: AtomicU64 = AtomicU64::new(0);
    let partial = dir.join(format!("{}.{}.part", model.file, ATTEMPT.fetch_add(1, Ordering::Relaxed)));
    let done = fetch(model, &partial, cancel, on_progress).and_then(|()| {
        let target = dir.join(model.file);
        fs::rename(&partial, &target)?;
        Ok(target)
    });
    if done.is_err() {
        // half a model is hundreds of megabytes of nothing
        let _ = fs::remove_file(&partial);
    }
    done
}

/// Deletes what downloads left behind when the app quit in the middle. Call it at launch only.
pub fn clean_up(dir: &Path) {
    for entry in fs::read_dir(dir).into_iter().flatten().flatten() {
        if entry.path().extension().is_some_and(|extension| extension == "part") {
            let _ = fs::remove_file(entry.path());
        }
    }
}

/// Streams the model into `partial` and checks it.
fn fetch(
    model: &Model,
    partial: &Path,
    cancel: &AtomicBool,
    mut on_progress: impl FnMut(u64, u64),
) -> Result<(), DownloadError> {
    let client = reqwest::blocking::Client::builder()
        .connect_timeout(Duration::from_secs(15))
        // for each read, not the whole: a server gone quiet ends the download
        .timeout(Duration::from_secs(30))
        .build()
        .map_err(|error| DownloadError::Network(error.to_string()))?;
    let mut response = client
        .get(model.url)
        .send()
        .and_then(|response| response.error_for_status())
        .map_err(|error| DownloadError::Network(error.to_string()))?;
    let total = response.content_length().unwrap_or(model.bytes);

    let mut file = File::create(partial)?;
    let mut hasher = Sha256::new();
    let mut buffer = vec![0; 1 << 20];
    let mut received = 0;
    let mut last_report = Instant::now();
    loop {
        if cancel.load(Ordering::Relaxed) {
            return Err(DownloadError::Cancelled);
        }
        let read = response.read(&mut buffer).map_err(|error| DownloadError::Network(error.to_string()))?;
        if read == 0 {
            break;
        }
        hasher.update(&buffer[..read]);
        file.write_all(&buffer[..read])?;
        received += read as u64;
        if last_report.elapsed() >= PROGRESS_INTERVAL {
            on_progress(received, total);
            last_report = Instant::now();
        }
    }
    file.sync_all()?;
    if format!("{:x}", hasher.finalize()) != model.sha256 {
        return Err(DownloadError::Checksum);
    }
    on_progress(received, total);
    Ok(())
}
