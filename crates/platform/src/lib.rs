//! Operating-system integration: the hotkey, reading other apps, inserting text, permissions,
//! muting other sound, opening at login, running only once and the system spelling dictionary.
//!
//! Each module keeps its shared types and documented entry points in `mod.rs` and has one
//! submodule per system (`macos`, `windows`, `linux`) behind `#[cfg(target_os = …)]`. The rest
//! of the app calls the same functions everywhere; supporting another system means adding one
//! submodule to each module with the same functions.
//!
//! Text read from other apps is private: nothing here logs it, only counts.

#[cfg(not(any(target_os = "macos", target_os = "windows", target_os = "linux")))]
compile_error!("道 runs on macOS, Windows and Linux.");

mod error;
pub mod focus;
pub mod hotkey;
pub mod insert;
pub mod instance;
pub mod login;
pub mod permissions;
pub mod quiet;
pub mod spelling;

#[cfg(target_os = "windows")]
mod com;

pub use error::PlatformError;
