//! Everything the app holds while it runs, reachable from commands and threads through
//! `app.state::<AppState>()`.

use std::path::PathBuf;
use std::sync::{Mutex, MutexGuard};

use crate::catalogs::Catalogs;
use crate::models::Downloads;
use crate::recognizers::Recognizers;
use crate::session::Dictations;
use crate::settings::{Settings, SettingsFile};
use crate::stores::{Dictionary, History, Suggestions};

pub struct Dirs {
    /// Settings, history, dictionary and style edits.
    pub config: PathBuf,
    /// Downloaded recognition models.
    pub models: PathBuf,
    /// Copies that can be read again, such as the services' model lists.
    pub cache: PathBuf,
}

pub struct AppState {
    pub dirs: Dirs,
    pub dictations: Dictations,
    pub recognizers: Recognizers,
    pub downloads: Downloads,
    pub catalogs: Catalogs,
    settings: Mutex<SettingsFile>,
    history: Mutex<History>,
    dictionary: Mutex<Dictionary>,
    suggestions: Mutex<Suggestions>,
    hotkey: Mutex<Option<platform::hotkey::Listener>>,
}

impl AppState {
    pub fn load(dirs: Dirs, dictations: Dictations) -> Self {
        Self {
            settings: Mutex::new(SettingsFile::load(&dirs.config)),
            history: Mutex::new(History::load(&dirs.config)),
            dictionary: Mutex::new(Dictionary::load(&dirs.config)),
            suggestions: Mutex::new(Suggestions::load(&dirs.config)),
            hotkey: Mutex::new(None),
            recognizers: Recognizers::default(),
            downloads: Downloads::default(),
            catalogs: Catalogs::load(&dirs.cache),
            dictations,
            dirs,
        }
    }

    /// A copy of the settings: cheap, and no lock is held while a dictation runs.
    pub fn settings(&self) -> Settings {
        lock(&self.settings).get().clone()
    }

    /// The user may have changed this in the system's own settings since.
    pub fn read_launch_at_login(&self) {
        let mut settings = lock(&self.settings);
        if let Some(on) = platform::login::is_on().filter(|&on| on != settings.get().launch_at_login)
            && let Err(error) = settings.update(&serde_json::json!({ "launchAtLogin": on }))
        {
            log::warn!("settings not saved: {error}");
        }
    }

    pub fn settings_file(&self) -> MutexGuard<'_, SettingsFile> {
        lock(&self.settings)
    }

    pub fn history(&self) -> MutexGuard<'_, History> {
        lock(&self.history)
    }

    pub fn dictionary(&self) -> MutexGuard<'_, Dictionary> {
        lock(&self.dictionary)
    }

    pub fn suggestions(&self) -> MutexGuard<'_, Suggestions> {
        lock(&self.suggestions)
    }

    pub fn set_hotkey_listener(&self, listener: Option<platform::hotkey::Listener>) {
        *lock(&self.hotkey) = listener;
    }
}

/// A poisoned lock only means a thread panicked while holding it; the data is still usable.
fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
}
