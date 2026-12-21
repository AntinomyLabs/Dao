//! The system permissions as the windows see them. While one is missing they are read again
//! every second, so a grant made in System Settings shows at once and the hotkey starts as soon
//! as it is allowed. Once all are in place and the hotkey is heard, the watch ends.

use std::collections::BTreeMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread;
use std::time::Duration;

use platform::permissions::{self, PermissionKind, PermissionState};
use tauri::{AppHandle, Manager};

use crate::state::AppState;
use crate::{events, hotkey, windows};

/// Always in the same order, which is how the window lists them.
pub type Permissions = BTreeMap<PermissionKind, PermissionState>;

/// A read is a few system calls; once a second is quick enough to feel immediate.
const EVERY: Duration = Duration::from_secs(1);
static WATCHING: AtomicBool = AtomicBool::new(false);

pub fn current() -> Permissions {
    PermissionKind::ALL.into_iter().map(|kind| (kind, permissions::check(kind))).collect()
}

pub fn all_granted() -> bool {
    current().values().all(|state| state.is_ok())
}

/// Starts the watch, unless one is running already.
pub fn watch(app: &AppHandle) {
    if WATCHING.swap(true, Ordering::SeqCst) {
        return;
    }
    let app = app.clone();
    let started = thread::Builder::new().name("permissions".into()).spawn(move || {
        let mut last = current();
        loop {
            let allowed = last.values().all(|state| state.is_ok());
            if allowed && app.state::<AppState>().has_hotkey_listener() {
                break;
            }
            thread::sleep(EVERY);
            let now = current();
            if now != last {
                changed(&app, &last, &now);
                last = now;
            } else if allowed {
                // The system may need a moment after a grant before it lets keys be heard.
                let app = app.clone();
                let _ = app.clone().run_on_main_thread(move || drop(hotkey::start(&app)));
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
