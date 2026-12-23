//! Online services: speech recognition ([`transcription`]) and language models ([`llm`]), all
//! over shared HTTP clients so connections are reused.
//!
//! Every call here blocks. Make them from a plain thread such as the dictation session's worker,
//! never from inside an async task: the blocking HTTP client panics there.

mod address;
pub mod catalog;
mod failure;
mod http;
pub mod llm;
#[cfg(test)]
mod test_server;
pub mod transcription;

pub use address::origin;
pub use http::warm;
