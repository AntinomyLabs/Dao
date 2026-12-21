//! Windows: COM, which UI Automation and the spell checker are built on.

use std::cell::Cell;

use windows::Win32::System::Com::{COINIT_MULTITHREADED, CoInitializeEx};

/// Joins the calling thread to the multithreaded apartment, once per thread. UI Automation
/// objects made there may be used from any thread in it, which is what lets a `FocusTarget`
/// move between threads. A thread that is already single-threaded (a UI thread) stays so;
/// calls from it still work, only slower.
pub(crate) fn ensure_mta() {
    thread_local! {
        static JOINED: Cell<bool> = const { Cell::new(false) };
    }
    JOINED.with(|joined| {
        if !joined.replace(true) {
            // SAFETY: no reserved argument; a failure (already single-threaded) is harmless.
            let _ = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) };
        }
    });
}
