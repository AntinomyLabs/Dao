//! The system permissions as the windows see them. While one is missing they are read again
//! every second, so a grant made in System Settings shows at once and the hotkey starts as soon
//! as it is allowed. Once all are in place the watch ends.

use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread;
use std::time::Duration;

use platform::permissions::{self, PermissionKind, PermissionState};
use tauri::AppHandle;

use crate::{events, hotkey, windows};

pub type Permissions = HashMap<PermissionKind, PermissionState>;

/// A read is a few system calls; once a second is quick enough to feel immediate.
const EVERY: Duration = Duration::from_secs(1);
static WATCHING: AtomicBool = AtomicBool::new(false);

pub fn current() -> Permissions {
    PermissionKind::ALL.into_iter().map(|kind| (kind, permissions::check(kind))).collect()
}

/// Starts the watch, unless one is running already.
pub fn watch(app: &AppHandle) {
    if WATCHING.swap(true, Ordering::SeqCst) {
        return;
    }
    let app = app.clone();
    let started = thread::Builder::new().name("permissions".into()).spawn(move || {
        let mut last = current();
        while !last.values().all(|state| state.is_ok()) {
            thread::sleep(EVERY);
            let now = current();
            if now != last {
                changed(&app, &last, &now);
                last = now;
            }
        }
        WATCHING.store(false, Ordering::SeqCst);
    });
    if started.is_err() {
        WATCHING.store(false, Ordering::SeqCst);
    }
}

fn changed(app: &AppHandle, before: &Permissions, now: &Permissions) {
    events::permissions_changed(app, now);
    let is_ok = |map: &Permissions, kind| map.get(&kind).is_some_and(|state| state.is_ok());
    let granted = |kind| !is_ok(before, kind) && is_ok(now, kind);
    let accessibility = granted(PermissionKind::Accessibility);
    if accessibility || granted(PermissionKind::InputMonitoring) {
        let app = app.clone();
        let _ = app.clone().run_on_main_thread(move || {
            // The hotkey needs these; it could not start without them.
            hotkey::listen(&app);
            // Accessibility is granted in System Settings, away from 道: come back to show it worked.
            if accessibility {
                windows::show_main(&app);
            }
        });
    }
}
