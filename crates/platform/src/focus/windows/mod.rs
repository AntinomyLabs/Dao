//! Windows: UI Automation for the focused element and the window, Win32 for the foreground
//! window and its process.

mod app;
mod text;
pub(crate) mod uia;
mod window;

use uiautomation::UIElement;
use windows::Win32::UI::WindowsAndMessaging::{GetForegroundWindow, GetWindowThreadProcessId};

use super::{FocusTarget, FocusedText, Reach, Selected, WindowRead};
use crate::com::ensure_mta;
use uia::{Element, cache_request, with_automation};

/// The foreground window and the focused element in it.
#[derive(Clone)]
pub(crate) struct Handle {
    /// The top-level window (an HWND), to bring it back to the front.
    pub window: isize,
    pub element: Option<Element>,
}

/// Where neither is known, the window has to do.
pub(super) fn is_same_element(one: &Handle, other: &Handle) -> bool {
    if one.window != other.window {
        return false;
    }
    match (&one.element, &other.element) {
        (Some(one), Some(other)) => {
            with_automation(|automation| automation.compare_elements(&one.0, &other.0).ok()).unwrap_or(false)
        }
        (None, None) => true,
        _ => false,
    }
}

pub(super) fn focused_target() -> Option<FocusTarget> {
    // SAFETY: no arguments.
    let window = unsafe { GetForegroundWindow() };
    if window.is_invalid() {
        return None;
    }
    let mut window_pid = 0u32;
    // SAFETY: `window_pid` is a valid place for the result.
    unsafe { GetWindowThreadProcessId(window, Some(&mut window_pid)) };

    let element = with_automation(|automation| {
        let request = cache_request(automation, false)?;
        automation.get_focused_element_build_cache(&request).ok()
    });
    let mut pid = window_pid;
    let (mut app_id, mut app_name) = app::names(pid);
    // The windows of Store apps belong to this one; the focused element knows the real process.
    // Not asked otherwise: web content runs in a process of its own, also 道's.
    if app_id.eq_ignore_ascii_case(STORE_APPS_FRAME)
        && let Some(content) = element.as_ref().and_then(process_of)
    {
        pid = content;
        (app_id, app_name) = app::names(pid);
    }
    let editable = element.as_ref().is_some_and(uia::takes_text);
    Some(FocusTarget {
        app_id,
        app_name,
        pid,
        editable,
        handle: Handle { window: window.0 as isize, element: element.map(Element) },
    })
}

const STORE_APPS_FRAME: &str = "ApplicationFrameHost.exe";

/// The process that draws `element`, fetched with [`cache_request`].
fn process_of(element: &UIElement) -> Option<u32> {
    element.get_cached_process_id().ok().and_then(|pid| u32::try_from(pid).ok()).filter(|&pid| pid != 0)
}

pub(super) fn snapshot(target: &FocusTarget) -> FocusedText {
    ensure_mta();
    target.handle.element.as_ref().map(|element| text::snapshot(&element.0)).unwrap_or_default()
}

pub(super) fn selected(target: &FocusTarget, limit: usize) -> Selected {
    ensure_mta();
    target.handle.element.as_ref().map_or(Selected::Unknown, |element| text::selected(&element.0, limit))
}

pub(super) fn text_around_cursor(target: &FocusTarget, reach: Reach) -> Option<(String, String)> {
    ensure_mta();
    text::around_cursor(&target.handle.element.as_ref()?.0, reach)
}

pub(super) fn read_window(target: &FocusTarget, _keep_waiting: &dyn Fn() -> bool) -> WindowRead {
    window::read(target)
}

/// Windows are readable at once here.
pub(super) fn prepare(_apps: Vec<String>) {}

pub(super) fn slow_apps() -> Vec<String> {
    Vec::new()
}

pub(super) fn is_editable(target: &FocusTarget) -> bool {
    let Some(element) = &target.handle.element else {
        return false;
    };
    with_automation(|automation| {
        let request = cache_request(automation, false)?;
        let fresh = element.0.build_updated_cache(&request).ok()?;
        Some(uia::takes_text(&fresh))
    })
    .unwrap_or(false)
}
