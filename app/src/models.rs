//! On-device models for the Settings page: list, download with progress, delete.

use std::collections::HashMap;
use std::fs;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::thread;

use serde::Serialize;
use speech::local::{self, DownloadError, MODELS};
use tauri::{AppHandle, Manager};

use crate::events::{self, ModelDownload};
use crate::session::{Cause, Why};
use crate::state::AppState;

/// A model as the UI shows it. Field names match `LocalModel` in ui/shared/api.ts.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ModelView {
    id: &'static str,
    name: &'static str,
    languages: &'static str,
    size_mb: u64,
    installed: bool,
    /// Its progress comes as events; a window opened in the middle knows from this to expect them.
    downloading: bool,
    note: &'static str,
}

/// Downloads in progress, each with its cancel flag. What the windows hear of one is sent while
/// the lock is held, so nothing of a download comes after its end.
#[derive(Default)]
pub struct Downloads {
    active: Mutex<HashMap<&'static str, Arc<AtomicBool>>>,
}

impl Downloads {
    /// Counts `id` as downloading; returns its cancel flag, or `None` if it was already.
    fn begin(&self, id: &'static str) -> Option<Arc<AtomicBool>> {
        let mut active = self.lock();
        if active.contains_key(id) {
            return None;
        }
        let cancel = Arc::new(AtomicBool::new(false));
        active.insert(id, Arc::clone(&cancel));
        Some(cancel)
    }

    /// Runs `say` unless the download with this `cancel` flag is over. Another of the same model
    /// may be under way by then.
    fn progress(&self, id: &str, cancel: &Arc<AtomicBool>, say: impl FnOnce()) {
        let active = self.lock();
        if active.get(id).is_some_and(|current| Arc::ptr_eq(current, cancel)) {
            say();
        }
    }

    /// The download with this `cancel` flag is done: runs `say`, unless it was cancelled before.
    fn end(&self, id: &str, cancel: &Arc<AtomicBool>, say: impl FnOnce()) {
        let mut active = self.lock();
        if active.get(id).is_some_and(|current| Arc::ptr_eq(current, cancel)) {
            active.remove(id);
            say();
        }
    }

    /// Stops the download of `id` and runs `say`, if there is one.
    fn cancel(&self, id: &str, say: impl FnOnce()) {
        let mut active = self.lock();
        if let Some(cancel) = active.remove(id) {
            cancel.store(true, Ordering::Relaxed);
            say();
        }
    }

    fn is_active(&self, id: &str) -> bool {
        self.lock().contains_key(id)
    }

    fn lock(&self) -> MutexGuard<'_, HashMap<&'static str, Arc<AtomicBool>>> {
        self.active.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

pub fn list(state: &AppState) -> Vec<ModelView> {
    MODELS
        .iter()
        .map(|model| ModelView {
            id: model.id,
            name: model.name,
            languages: model.languages,
            size_mb: model.size_mb(),
            // asked first: when it ends in between, the file is there
            downloading: state.downloads.is_active(model.id),
            installed: local::installed_path(model, &state.dirs.models).is_some(),
            note: model.note,
        })
        .collect()
}

/// Starts downloading in the background; progress and the end arrive as events.
pub fn download(app: &AppHandle, id: &str) -> Result<(), String> {
    let model = local::find(id).ok_or_else(|| format!("unknown model {id}"))?;
    let Some(cancel) = app.state::<AppState>().downloads.begin(model.id) else {
        return Ok(());
    };
    let app = app.clone();
    thread::spawn(move || {
        let state = app.state::<AppState>();
        let progress = |received, total| {
            state.downloads.progress(model.id, &cancel, || {
                events::model_download(&app, ModelDownload { id: model.id, received, total, done: false, error: None });
            });
        };
        let result = local::download(model, &state.dirs.models, &cancel, progress);
        let error = result.as_ref().err().map(|error| match error {
            DownloadError::Network(_) => Why { cause: Cause::Network, detail: error.to_string() },
            _ => Why { cause: Cause::Other, detail: error.to_string() },
        });
        state.downloads.end(model.id, &cancel, || {
            events::model_download(
                &app,
                ModelDownload { id: model.id, received: 0, total: model.bytes, done: true, error },
            );
        });
        if result.is_ok() {
            state.recognizers.preload(&state.settings(), &state.dirs.models);
        }
    });
    Ok(())
}

/// Stops a download of it. Another can start at once; this one cleans up after itself, which may
/// take until its connection says something or gives up.
pub fn cancel_download(app: &AppHandle, id: &str) {
    app.state::<AppState>().downloads.cancel(id, || {
        // over, and nothing to say about it: it was the user's own doing
        let error = Some(Why { cause: Cause::None, detail: String::new() });
        events::model_download(app, ModelDownload { id, received: 0, total: 0, done: true, error });
    });
}

/// Unloads it, and deletes the file.
pub fn delete(state: &AppState, id: &str) -> Result<(), String> {
    let model = local::find(id).ok_or_else(|| format!("unknown model {id}"))?;
    state.recognizers.forget_local(model.id);
    match local::installed_path(model, &state.dirs.models) {
        Some(path) => fs::remove_file(path).map_err(|e| e.to_string()),
        None => Ok(()),
    }
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use super::*;

    #[test]
    fn nothing_is_said_of_a_download_after_its_end() {
        let downloads = Downloads::default();
        let said = Mutex::new(Vec::new());
        let say = |what| said.lock().unwrap().push(what);
        let first = downloads.begin("model").unwrap();
        assert!(downloads.is_active("model") && downloads.begin("model").is_none(), "one at a time");

        // Cancel comes just as progress is being sent
        thread::scope(|scope| {
            downloads.progress("model", &first, || {
                scope.spawn(|| downloads.cancel("model", || say("cancelled")));
                thread::sleep(Duration::from_millis(50));
                say("progress");
            });
        });
        assert!(first.load(Ordering::Relaxed) && !downloads.is_active("model"));
        downloads.progress("model", &first, || say("late progress"));

        let second = downloads.begin("model").unwrap();
        downloads.progress("model", &first, || say("late progress"));
        downloads.end("model", &first, || say("late end"));
        assert!(downloads.is_active("model"), "the first one's end is not the second one's");
        downloads.end("model", &second, || say("done"));
        downloads.cancel("model", || say("late cancel"));
        assert_eq!(*said.lock().unwrap(), ["progress", "cancelled", "done"]);
    }
}
