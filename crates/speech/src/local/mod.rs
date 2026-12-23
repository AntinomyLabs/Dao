//! On-device recognition with transcribe.cpp (GGUF models; Metal on macOS). Models are
//! downloaded on request into the app's data folder and verified before use.

mod catalog;
mod download;
mod engine;
mod join;
mod made_up;
mod moss;
mod pieces;

pub use catalog::{DEFAULT_MODEL, MODELS, Model, find};
pub use download::{DownloadError, clean_up, download, installed_path};
pub use engine::{LocalRecognizer, rest_when_idle};
