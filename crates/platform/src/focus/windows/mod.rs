//! Windows: UI Automation for the focused element and the window, Win32 for the foreground
//! window and its process.

mod app;
mod text;
pub(crate) mod uia;
mod window;

use windows::Win32::UI::WindowsAndMessaging::{GetForegroundWindow, GetWindowThreadProcessId};

use super::{FocusTarget, FocusedText, Reach, Selected, WindowRead};
use crate::com::ensure_mta;
use uia::{Element, cache_request, facts, with_automation};

/// The foreground window and the focused element in it.
#[derive(Clone)]
pub(crate) struct Handle {
    /// The top-level window (an HWND), to bring it back to the front.
    pub window: isize,
    pub element: Option<Element>,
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
    // Store apps run inside ApplicationFrameHost; the focused element knows the real process.
    let pid = element
        .as_ref()
        .and_then(|element| element.get_cached_process_id().ok())
        .and_then(|pid| u32::try_from(pid).ok())
        .filter(|&pid| pid != 0)
        .unwrap_or(window_pid);
    let editable = element.as_ref().is_some_and(|element| uia::is_editable(&facts(element)));
    let (app_id, app_name) = app::names(pid);
    Some(FocusTarget {
        app_id,
        app_name,
        pid,
        editable,
        handle: Handle { window: window.0 as isize, element: element.map(Element) },
    })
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
        Some(uia::is_editable(&facts(&fresh)))
    })
    .unwrap_or(false)
}
