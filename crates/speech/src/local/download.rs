use std::fs::{self, File};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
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
    mut on_progress: impl FnMut(u64, u64),
) -> Result<PathBuf, DownloadError> {
    fs::create_dir_all(dir)?;
    let target = dir.join(model.file);
    let partial = dir.join(format!("{}.part", model.file));

    let client = reqwest::blocking::Client::builder()
        .connect_timeout(Duration::from_secs(15))
        .timeout(None)
        .build()
        .map_err(|error| DownloadError::Network(error.to_string()))?;
    let mut response = client
        .get(model.url)
        .send()
        .and_then(|response| response.error_for_status())
        .map_err(|error| DownloadError::Network(error.to_string()))?;
    let total = response.content_length().unwrap_or(model.bytes);

    let mut file = File::create(&partial)?;
    let mut hasher = Sha256::new();
    let mut buffer = vec![0; 1 << 20];
    let mut received = 0;
    let mut last_report = Instant::now();
    loop {
        if cancel.load(Ordering::Relaxed) {
            drop(file);
            let _ = fs::remove_file(&partial);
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
    drop(file);

    if format!("{:x}", hasher.finalize()) != model.sha256 {
        let _ = fs::remove_file(&partial);
        return Err(DownloadError::Checksum);
    }
    fs::rename(&partial, &target)?;
    on_progress(received, total);
    Ok(target)
}
