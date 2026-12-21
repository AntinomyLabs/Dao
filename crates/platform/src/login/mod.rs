//! Opening 道 when the user logs in, and telling that apart from the user opening it.
//!
//! Each system keeps this itself, where the user can also turn it off: Login Items in System
//! Settings on macOS, Startup apps on Windows, the autostart folder on Linux.

#[cfg(target_os = "linux")]
mod linux;
#[cfg(target_os = "macos")]
mod macos;
#[cfg(target_os = "windows")]
mod windows;

#[cfg(target_os = "linux")]
use linux as sys;
#[cfg(target_os = "macos")]
use macos as sys;
#[cfg(target_os = "windows")]
use windows as sys;

use crate::PlatformError;

/// Passed by Windows and Linux when they open 道 at login. macOS says so by itself.
#[cfg(not(target_os = "macos"))]
const AT_LOGIN: &str = "--at-login";

/// Whether the system opens 道 at login now. `None` when it does not know this copy of 道, such
/// as one run from a build folder.
pub fn is_on() -> Option<bool> {
    sys::is_on()
}

/// Asks the system to open 道 at login, or to stop doing so.
pub fn set(on: bool) -> Result<(), PlatformError> {
    sys::set(on)
}

/// Whether this run was started by the system at login. Call it while the app starts up: macOS
/// says so only then.
pub fn opened_at_login() -> bool {
    #[cfg(target_os = "macos")]
    return sys::opened_at_login();
    #[cfg(not(target_os = "macos"))]
    std::env::args().any(|argument| argument == AT_LOGIN)
}
