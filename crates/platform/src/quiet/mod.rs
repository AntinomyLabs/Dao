//! Muting the computer while the user speaks: music and videos do not distract, and the
//! microphone does not hear them.
//!
//! What plays goes on silently, whichever app plays it. An output the user muted stays as it is.

#[cfg(target_os = "linux")]
mod linux;
#[cfg(target_os = "macos")]
mod macos;
#[cfg(target_os = "windows")]
mod windows;

use std::sync::{Mutex, MutexGuard, PoisonError};

#[cfg(target_os = "linux")]
use linux as sys;
#[cfg(target_os = "macos")]
use macos as sys;
#[cfg(target_os = "windows")]
use windows as sys;

/// The output that is muted now, and by this app: only that one gets its sound back.
static MUTED: Mutex<Option<sys::Output>> = Mutex::new(None);

/// The computer is muted until this is dropped.
#[must_use]
pub struct Quiet(());

impl Drop for Quiet {
    fn drop(&mut self) {
        end();
    }
}

/// Mutes the output in use. One that cannot be muted, as some monitors, plays on.
pub fn begin() -> Quiet {
    let mut muted = muted();
    if muted.is_none() {
        *muted = sys::audible_output().filter(|output| sys::set_muted(output, true));
    }
    Quiet(())
}

/// Gives the sound back now, whoever still holds a [`Quiet`]: for when the app quits.
pub fn end() {
    if let Some(output) = muted().take()
        && !sys::set_muted(&output, false)
    {
        log::warn!("the sound could not be turned on again");
    }
}

fn muted() -> MutexGuard<'static, Option<sys::Output>> {
    MUTED.lock().unwrap_or_else(PoisonError::into_inner)
}
