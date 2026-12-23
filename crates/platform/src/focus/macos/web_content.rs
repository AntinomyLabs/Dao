//! Electron apps (Claude, VS Code, Slack, Notion, …) show assistive apps only their window frame
//! until asked for more: the web content inside has no elements, so no field, cursor or text can
//! be read. Setting `AXManualAccessibility` on the app is Electron's switch for that. Native apps
//! refuse the attribute and nothing changes; Chrome and Safari build their tree when asked anyway.
//!
//! The content follows about 2.5 s after the switch, longer than many a dictation. So the switch
//! goes on when the user first dictates into an app, and from then on as soon as that app starts
//! or comes to the front, before the next dictation needs it. Apps never dictated into are left
//! alone: some change how they work once it is on, taking it for a screen reader.

use std::collections::{BTreeSet, HashMap};
use std::ptr::NonNull;
use std::sync::{LazyLock, Mutex, MutexGuard, PoisonError};
use std::thread;
use std::time::{Duration, Instant};

use block2::RcBlock;
use objc2_app_kit::{
    NSRunningApplication, NSWorkspace, NSWorkspaceApplicationKey, NSWorkspaceDidActivateApplicationNotification,
};
use objc2_foundation::{NSNotification, NSString};

use super::ax::Element;

const MANUAL_ACCESSIBILITY: &str = "AXManualAccessibility";
/// The focused field is there this soon when the content was on before 道 started; waited once
/// per app launch, before the dictation reads the field.
const FIELD_READY: Duration = Duration::from_millis(120);
/// Until this long after the switch, a window with little in it is taken to be unfinished.
const WINDOW_READY: Duration = Duration::from_secs(10);
/// An app that is still starting does not answer yet: it is asked this often, a second apart.
const TRIES: usize = 8;

#[derive(Default)]
struct Asked {
    /// The processes that answered, with when the switch went on (`None`: the app refused it).
    processes: HashMap<u32, Option<Instant>>,
    /// The bundle ids of the apps that took it, in this run or an earlier one.
    apps: BTreeSet<String>,
}

fn asked() -> MutexGuard<'static, Asked> {
    static ASKED: LazyLock<Mutex<Asked>> = LazyLock::new(Mutex::default);
    ASKED.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Turns on the web content of app `pid` the first time it is dictated into. True when it was
/// just turned on: elements read before are from the empty tree, so read them again.
pub(super) fn turn_on(pid: u32) -> bool {
    if pid == std::process::id() || asked().processes.contains_key(&pid) || switch(pid) != Some(true) {
        return false;
    }
    log::info!("turned on the web content of an Electron app");
    let (app_id, _) = super::app_names(pid);
    if !app_id.is_empty() {
        asked().apps.insert(app_id);
    }
    thread::sleep(FIELD_READY);
    true
}

/// Sets the switch and notes the answer; without one (`None`), the app is asked again next time.
fn switch(pid: u32) -> Option<bool> {
    let on = Element::application(pid).set_flag(MANUAL_ACCESSIBILITY, true)?;
    asked().processes.insert(pid, on.then(Instant::now));
    Some(on)
}

/// The switch went on moments ago, so the tree may still be growing.
pub(super) fn is_growing(pid: u32) -> bool {
    let since = asked().processes.get(&pid).copied().flatten();
    since.is_some_and(|at| at.elapsed() < WINDOW_READY)
}

/// The apps that took the switch so far, by bundle id.
pub(super) fn apps() -> Vec<String> {
    asked().apps.iter().cloned().collect()
}

/// Turns on the web content of `apps`: of those running now, and of each as it comes to the front.
pub(super) fn prepare(apps: Vec<String>) {
    for id in &apps {
        let running = NSRunningApplication::runningApplicationsWithBundleIdentifier(&NSString::from_str(id));
        running.iter().for_each(|app| turn_on_soon(&app));
    }
    asked().apps.extend(apps);

    let activated = RcBlock::new(|notification: NonNull<NSNotification>| {
        // SAFETY: the notification is valid for the length of the call.
        let info = unsafe { notification.as_ref() }.userInfo();
        // SAFETY: the key is a constant of AppKit.
        let app = info.and_then(|info| info.objectForKey(unsafe { NSWorkspaceApplicationKey }));
        let Some(app) = app.and_then(|app| app.downcast::<NSRunningApplication>().ok()) else { return };
        let is_known = app.bundleIdentifier().is_some_and(|id| asked().apps.contains(&id.to_string()));
        if is_known {
            turn_on_soon(&app);
        }
    });
    // SAFETY: the block takes the notification it is promised and touches only thread-safe
    // state; with no queue it runs where the notification is posted, on the main thread.
    let observer = unsafe {
        NSWorkspace::sharedWorkspace().notificationCenter().addObserverForName_object_queue_usingBlock(
            Some(NSWorkspaceDidActivateApplicationNotification),
            None,
            None,
            &activated,
        )
    };
    // Dropping it would not end the observation, but nothing ever ends it: it lasts as long as 道.
    std::mem::forget(observer);
}

/// On a thread of its own, since an app that is starting takes a while to answer.
fn turn_on_soon(app: &NSRunningApplication) {
    let Ok(pid) = u32::try_from(app.processIdentifier()) else { return };
    if asked().processes.contains_key(&pid) {
        return;
    }
    thread::spawn(move || {
        for _ in 0..TRIES {
            if asked().processes.contains_key(&pid) {
                return;
            }
            if let Some(on) = switch(pid) {
                log::info!("web content of an app dictated into before: {}", if on { "on" } else { "refused" });
                return;
            }
            thread::sleep(Duration::from_secs(1));
        }
    });
}
