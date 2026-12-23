//! Audio capture and speech recognition. Every recognizer, on-device or online, implements
//! [`Recognizer`]; the app picks one from the settings and never needs to know which it is.

pub mod apple;
mod audio;
mod devices;
mod level;
pub mod local;
mod mix;
mod recognizer;
mod recorder;
mod resample;

pub use audio::{Audio, SAMPLE_RATE};
pub use devices::input_devices;
pub use recognizer::{RecognitionError, RecognitionRequest, Recognizer};
pub use recorder::{RecordError, Recorded, Recorder};
