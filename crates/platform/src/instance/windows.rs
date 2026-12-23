//! Windows: a named event. Whoever makes it is the only one; whoever finds it there sets it off.
//! It is gone with the process, however that ends.

use std::os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle};
use std::thread;

use windows::Win32::Foundation::{ERROR_ALREADY_EXISTS, GetLastError, HANDLE, WAIT_OBJECT_0};
use windows::Win32::System::Threading::{CreateEventW, INFINITE, SetEvent, WaitForSingleObject};
use windows::Win32::UI::WindowsAndMessaging::{ASFW_ANY, AllowSetForegroundWindow};
use windows::core::{PCWSTR, w};

/// One per login, since each user has their own 道.
const NAME: PCWSTR = w!(r"Local\com.aetherallan.dao.opened-again");

/// `None` when the system made no event: 道 then runs without knowing of others.
pub(super) struct Claim(Option<OwnedHandle>);

/// The event of the one that runs already.
pub(super) struct Other(OwnedHandle);

pub(super) fn claim() -> Result<Claim, Other> {
    // SAFETY: the name is a valid wide string. It resets itself, so each call wakes the other once.
    let event = unsafe { CreateEventW(None, false, false, NAME) };
    // SAFETY: no arguments; read before any other call could change it.
    let is_there = unsafe { GetLastError() } == ERROR_ALREADY_EXISTS;
    let Ok(event) = event else { return Ok(Claim(None)) };
    // SAFETY: a valid handle that nothing else owns.
    let event = unsafe { OwnedHandle::from_raw_handle(event.0) };
    if is_there { Err(Other(event)) } else { Ok(Claim(Some(event))) }
}

impl Other {
    pub fn show(self) {
        // Windows lets only the app the user just opened come to the front. That is this one,
        // which passes it on.
        // SAFETY: plain calls; the handle is valid until `self` is dropped.
        unsafe {
            let _ = AllowSetForegroundWindow(ASFW_ANY);
            let _ = SetEvent(HANDLE(self.0.as_raw_handle()));
        }
    }
}

impl Claim {
    pub fn when_opened_again(self, show: impl Fn() + Send + 'static) {
        let Some(event) = self.0 else { return };
        let waits = thread::Builder::new().name("dao-opened-again".into()).spawn(move || {
            // SAFETY: this thread owns the event.
            while unsafe { WaitForSingleObject(HANDLE(event.as_raw_handle()), INFINITE) } == WAIT_OBJECT_0 {
                show();
            }
        });
        if let Err(error) = waits {
            log::warn!("道 will not show itself when opened again: {error}");
        }
    }
}
