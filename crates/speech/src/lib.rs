//! Audio capture and speech recognition. Every recognizer, on-device or online, implements
//! [`Recognizer`]; the app picks one from the settings and never needs to know which it is.

mod audio;
mod recognizer;

pub use audio::{Audio, SAMPLE_RATE};
pub use recognizer::{RecognitionError, RecognitionRequest, Recognizer};
