//! Everything the app holds while it runs, reachable from commands and threads through
//! `app.state::<AppState>()`.

use std::path::PathBuf;
use std::sync::{Mutex, MutexGuard};

use crate::catalogs::Catalogs;
use crate::models::Downloads;
use crate::recognizers::Recognizers;
use crate::session::{Cause, Dictations, Why};
use crate::settings::{Settings, SettingsFile};
use crate::stores::{Dictionary, History, HistoryItem, SlowApps, Suggestions};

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
    slow_apps: Mutex<SlowApps>,
    hotkey: Mutex<Option<platform::hotkey::Listener>>,
    /// The sample text of the walkthrough, while it shows how to change text by saying how.
    practice: Mutex<Option<String>>,
}

impl AppState {
    pub fn load(dirs: Dirs, dictations: Dictations) -> Self {
        Self {
            settings: Mutex::new(SettingsFile::load(&dirs.config)),
            history: Mutex::new(History::load(&dirs.config)),
            dictionary: Mutex::new(Dictionary::load(&dirs.config)),
            suggestions: Mutex::new(Suggestions::load(&dirs.config)),
            slow_apps: Mutex::new(SlowApps::load(&dirs.cache)),
            hotkey: Mutex::new(None),
            practice: Mutex::new(None),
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

    /// Called as the app quits.
    pub fn keep_unfinished(&self) {
        if !self.settings().save_history {
            return;
        }
        for take in self.dictations.unfinished() {
            let why = Why { cause: Cause::Quit, detail: String::new() };
            self.history().add_failed(HistoryItem::of(&take, Some(why)), &take.audio);
        }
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

    pub fn slow_apps(&self) -> MutexGuard<'_, SlowApps> {
        lock(&self.slow_apps)
    }

    pub fn practice(&self) -> Option<String> {
        lock(&self.practice).clone()
    }

    pub fn set_practice(&self, sample: Option<String>) {
        *lock(&self.practice) = sample;
    }

    pub fn has_hotkey_listener(&self) -> bool {
        lock(&self.hotkey).is_some()
    }

    pub fn set_hotkey_listener(&self, listener: Option<platform::hotkey::Listener>) {
        *lock(&self.hotkey) = listener;
    }
}

/// A poisoned lock only means a thread panicked while holding it; the data is still usable.
fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
}
