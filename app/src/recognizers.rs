//! Picks the recognizer the settings ask for. The on-device model is loaded once and kept,
//! since loading takes a moment; online services are cheap to set up per dictation.

use std::path::Path;
use std::sync::{Arc, Mutex};

use cloud::transcription::{OpenAiTranscriber, OpenRouterTranscriber};
use speech::local::{self, LocalRecognizer};
use speech::{RecognitionError, Recognizer};

use crate::keys::KeyName;
use crate::settings::{RecognitionProvider, Settings};

#[derive(Default)]
pub struct Recognizers {
    local: Mutex<Option<Loaded<LocalRecognizer>>>,
}

struct Loaded<R> {
    model_id: String,
    recognizer: Arc<R>,
}

impl Recognizers {
    pub fn for_settings(
        &self,
        settings: &Settings,
        models_dir: &Path,
    ) -> Result<Arc<dyn Recognizer>, RecognitionError> {
        settings.check_notice(settings.recognition.is_online()).map_err(RecognitionError::Setup)?;
        Ok(match settings.recognition {
            RecognitionProvider::Local => self.local(&settings.local_model, models_dir)?,
            RecognitionProvider::Apple => Arc::new(speech::apple::AppleRecognizer),
            RecognitionProvider::Openai => Arc::new(OpenAiTranscriber {
                api_key: settings.key(KeyName::Openai).map_err(RecognitionError::Transient)?,
                model: settings.open_ai_model.clone(),
            }),
            RecognitionProvider::Openrouter => Arc::new(OpenRouterTranscriber {
                api_key: settings.openrouter_key().map_err(RecognitionError::Transient)?,
                model: settings.open_router_model.clone(),
            }),
        })
    }

    /// The on-device recognizer for `model_id`, loading it if another (or none) is loaded.
    /// Holds the lock while loading, so a dictation that needs it waits instead of loading twice.
    pub fn local(&self, model_id: &str, models_dir: &Path) -> Result<Arc<LocalRecognizer>, RecognitionError> {
        let mut loaded = self.local.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
        switch(&mut loaded, model_id, || {
            let model =
                local::find(model_id).ok_or_else(|| RecognitionError::Setup(format!("unknown model {model_id}")))?;
            let path = local::installed_path(model, models_dir)
                .ok_or_else(|| RecognitionError::Setup(format!("Download {} in Settings → Recognition", model.name)))?;
            LocalRecognizer::load(&path)
        })
    }

    /// Loads the on-device model in the background if the settings use one, so the first
    /// dictation does not wait for it.
    pub fn preload(&self, settings: &Settings, models_dir: &Path) {
        let ready = match settings.recognition {
            RecognitionProvider::Local => self.local(&settings.local_model, models_dir).map(drop),
            // the system may still need its model for this language
            RecognitionProvider::Apple => speech::apple::prepare(settings.language),
            RecognitionProvider::Openai | RecognitionProvider::Openrouter => Ok(()),
        };
        if let Err(error) = ready {
            log::info!("recognizer not ready yet: {error}");
        }
    }

    /// Unloads the on-device model when something else recognizes now: it takes hundreds of
    /// megabytes. A dictation that is using it keeps it until it is done.
    pub fn forget_unused(&self, settings: &Settings) {
        if settings.recognition != RecognitionProvider::Local {
            *self.local.lock().unwrap_or_else(|poisoned| poisoned.into_inner()) = None;
        }
    }

    /// Unloads the on-device model `id` before its file is deleted, if that is the one loaded.
    pub fn forget_local(&self, id: &str) {
        let mut loaded = self.local.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
        loaded.take_if(|loaded| loaded.model_id == id);
    }
}

/// The recognizer `loaded` holds for `model_id`, or else the one `load` gives. The one before goes
/// first: two at once take over 2 GB, and it is of no use even if the new one cannot be loaded.
fn switch<R>(
    loaded: &mut Option<Loaded<R>>,
    model_id: &str,
    load: impl FnOnce() -> Result<R, RecognitionError>,
) -> Result<Arc<R>, RecognitionError> {
    if let Some(current) = loaded.as_ref().filter(|current| current.model_id == model_id) {
        return Ok(Arc::clone(&current.recognizer));
    }
    *loaded = None;
    let recognizer = Arc::new(load()?);
    *loaded = Some(Loaded { model_id: model_id.to_owned(), recognizer: Arc::clone(&recognizer) });
    Ok(recognizer)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_old_model_is_gone_before_the_new_one_is_loaded() {
        let mut loaded = None;
        let old = Arc::downgrade(&switch(&mut loaded, "old", || Ok("model")).unwrap());
        assert!(old.upgrade().is_some(), "kept for the next dictation");
        let again = switch(&mut loaded, "old", || panic!("it is loaded already")).unwrap();
        assert_eq!(*again, "model");
        drop(again);
        switch(&mut loaded, "new", || {
            assert!(old.upgrade().is_none());
            Ok("another")
        })
        .unwrap();
        let failed = switch(&mut loaded, "missing", || Err(RecognitionError::Setup("not there".into())));
        assert!(failed.is_err() && loaded.is_none(), "nothing uses the one before any more");
    }
}
