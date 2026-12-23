//! macOS: the Accessibility API (AXUIElement). Ported from ElegantWhisper's `FocusDetector`,
//! `AXFocusedTextContextReader` and `AXWindowTextReader`.

pub(crate) mod ax;
mod editable;
mod text;
mod web_content;
mod window;

use objc2_app_kit::{NSRunningApplication, NSWorkspace};

use super::{FocusTarget, FocusedText, Reach, Selected, WindowRead};
use ax::{Element, attr};

use editable::is_editable_element;

/// The focused element, when the app exposes one.
#[derive(Clone)]
pub(crate) struct Handle {
    pub element: Option<Element>,
}

/// Where the app names neither, there is nothing to tell them apart by.
pub(super) fn is_same_element(one: &Handle, other: &Handle) -> bool {
    one.element == other.element
}

pub(super) fn focused_target() -> Option<FocusTarget> {
    let mut focused = focused_element();
    let pid = focused.as_ref().and_then(Element::pid).or_else(frontmost_pid)?;
    if web_content::turn_on(pid) {
        focused = focused_element();
    }
    // Web pages often focus a wrapper; prefer the text field it stands for.
    let field = focused.as_ref().and_then(editable::editable_within);
    let editable = field.is_some();
    let element = field.or(focused);
    let (app_id, app_name) = app_names(pid);
    Some(FocusTarget { app_id, app_name, pid, editable, handle: Handle { element } })
}

pub(super) fn snapshot(target: &FocusTarget) -> FocusedText {
    target.handle.element.as_ref().map(text::snapshot).unwrap_or_default()
}

pub(super) fn selected(target: &FocusTarget, limit: usize) -> Selected {
    target.handle.element.as_ref().map_or(Selected::Unknown, |element| text::selected(element, limit))
}

pub(super) fn text_around_cursor(target: &FocusTarget, reach: Reach) -> Option<(String, String)> {
    text::around_cursor(target.handle.element.as_ref()?, reach)
}

pub(super) fn read_window(target: &FocusTarget, keep_waiting: &dyn Fn() -> bool) -> WindowRead {
    window::read(target, keep_waiting)
}

pub(super) fn prepare(apps: Vec<String>) {
    web_content::prepare(apps);
}

pub(super) fn slow_apps() -> Vec<String> {
    web_content::apps()
}

pub(super) fn is_editable(target: &FocusTarget) -> bool {
    target.handle.element.as_ref().is_some_and(is_editable_element)
}

/// The element with keyboard focus in the focused app.
fn focused_element() -> Option<Element> {
    let system = Element::system_wide();
    // Asking the focused app first gives better answers in browsers and Electron editors than
    // the system-wide shortcut alone.
    let app = system.element(attr::FOCUSED_APPLICATION);
    if let Some(element) = app.as_ref().and_then(|app| app.element(attr::FOCUSED_ELEMENT)) {
        return Some(element);
    }
    // With 道 in front the shortcut would end in our own windows, on this thread (see `ax`).
    let is_own = match &app {
        Some(app) => app.is_own(),
        None => frontmost_pid() == Some(std::process::id()),
    };
    if is_own { None } else { system.element(attr::FOCUSED_ELEMENT) }
}

/// The process of the app in front. Accessibility answers from the window server; AppKit's
/// answer (without the permission) is only as fresh as the main run loop's last update.
pub(crate) fn frontmost_pid() -> Option<u32> {
    let focused_app = Element::system_wide().element(attr::FOCUSED_APPLICATION);
    focused_app.and_then(|app| app.pid()).or_else(|| {
        let app = NSWorkspace::sharedWorkspace().frontmostApplication()?;
        u32::try_from(app.processIdentifier()).ok()
    })
}

/// The bundle id (empty for a process without one) and the name of process `pid`.
fn app_names(pid: u32) -> (String, Option<String>) {
    let Some(app) = running_app(pid) else {
        return (String::new(), None);
    };
    let id = app.bundleIdentifier().map(|id| id.to_string()).unwrap_or_default();
    let name = app.localizedName().map(|name| name.to_string());
    (id, name)
}

pub(crate) fn running_app(pid: u32) -> Option<objc2::rc::Retained<NSRunningApplication>> {
    NSRunningApplication::runningApplicationWithProcessIdentifier(i32::try_from(pid).ok()?)
}
