//! Online services: speech recognition ([`transcription`]) and language models ([`llm`]), all
//! over one shared HTTP client so connections are reused.
//!
//! Every call here blocks. Make them from a plain thread such as the dictation session's worker,
//! never from inside an async task: the blocking HTTP client panics there.

pub mod catalog;
mod failure;
mod http;
pub mod llm;
pub mod transcription;

pub use http::warm;
