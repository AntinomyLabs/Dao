//! One 道 at a time. A second one would hear the same hotkey, type every text twice and write over
//! the first one's settings and history. So when the user opens 道 while it waits in the tray, the
//! one that is there shows its window, and the new one ends.
//!
//! macOS sees to all of this itself (`RunEvent::Reopen` in the app).

#[cfg(target_os = "linux")]
mod linux;
#[cfg(target_os = "windows")]
mod windows;

#[cfg(target_os = "linux")]
use linux as sys;
#[cfg(target_os = "windows")]
use windows as sys;

/// This run is the only one, for as long as it lasts.
pub struct OnlyOne {
    #[cfg(not(target_os = "macos"))]
    claim: sys::Claim,
}

/// `None` when 道 is running already: that one was asked to show itself, and this one should end.
/// Call it before anything reads or writes 道's files.
pub fn claim() -> Option<OnlyOne> {
    #[cfg(target_os = "macos")]
    return Some(OnlyOne {});
    #[cfg(not(target_os = "macos"))]
    match sys::claim() {
        Ok(claim) => Some(OnlyOne { claim }),
        Err(other) => {
            // Opened by the system at login, it has nothing to show.
            if !crate::login::opened_at_login() {
                other.show();
            }
            None
        }
    }
}

impl OnlyOne {
    /// Calls `show`, on a thread of its own, each time the user opens 道 again.
    pub fn when_opened_again(self, show: impl Fn() + Send + Sync + 'static) {
        #[cfg(target_os = "macos")]
        drop(show);
        #[cfg(not(target_os = "macos"))]
        self.claim.when_opened_again(show);
    }
}
