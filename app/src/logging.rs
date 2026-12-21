//! Writes the log to a file (on macOS `~/Library/Logs/com.aetherallan.dao/dao.log`), so a problem
//! can be looked into after it happened. Lines say what happened, how much and how long, never
//! what was said or read on screen.

use std::fs::{self, File, OpenOptions};
use std::io::Write;
use std::path::Path;
use std::sync::Mutex;
use std::time::{SystemTime, UNIX_EPOCH};

use log::{Level, LevelFilter, Metadata, Record};

/// Past this size the log starts over, keeping the previous one as `dao.old.log`.
const MAX_BYTES: u64 = 2 * 1024 * 1024;
/// Our own crates log at Info; libraries only their warnings.
const OURS: [&str; 5] = ["dao", "cloud", "speech", "platform", "dictation"];

struct FileLog(Mutex<File>);

impl log::Log for FileLog {
    fn enabled(&self, metadata: &Metadata) -> bool {
        let crate_name = metadata.target().split("::").next().unwrap_or_default();
        metadata.level() <= if OURS.contains(&crate_name) { Level::Info } else { Level::Warn }
    }

    fn log(&self, record: &Record) {
        if !self.enabled(record.metadata()) {
            return;
        }
        let line = format!("{} {:<5} {}: {}\n", clock(), record.level(), record.target(), record.args());
        if let Ok(mut file) = self.0.lock() {
            let _ = file.write_all(line.as_bytes());
        }
    }

    fn flush(&self) {
        if let Ok(mut file) = self.0.lock() {
            let _ = file.flush();
        }
    }
}

/// Starts logging to `dir/dao.log`. Without a file the app runs on, unlogged.
pub fn init(dir: &Path) {
    let path = dir.join("dao.log");
    let opened = fs::create_dir_all(dir).and_then(|()| {
        if fs::metadata(&path).is_ok_and(|meta| meta.len() > MAX_BYTES) {
            fs::rename(&path, dir.join("dao.old.log"))?;
        }
        OpenOptions::new().create(true).append(true).open(&path)
    });
    match opened {
        Ok(file) => {
            // lives as long as the app
            if log::set_logger(Box::leak(Box::new(FileLog(Mutex::new(file))))).is_ok() {
                log::set_max_level(LevelFilter::Info);
                log::info!("道 {} started", env!("CARGO_PKG_VERSION"));
            }
        }
        Err(error) => eprintln!("no log file at {}: {error}", path.display()),
    }
}

/// UTC time of day with milliseconds, enough to line up the steps of one dictation.
fn clock() -> String {
    let millis = SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_millis());
    let seconds = millis / 1000;
    format!("{:02}:{:02}:{:02}.{:03}Z", seconds / 3600 % 24, seconds / 60 % 60, seconds % 60, millis % 1000)
}
