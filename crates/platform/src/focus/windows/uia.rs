//! UI Automation plumbing: one client per thread, bounded call times, and an element handle
//! that may move between threads.

use std::time::Duration;

use uiautomation::core::UICacheRequest;
use uiautomation::types::{ControlType, UIProperty};
use uiautomation::{UIAutomation, UIElement};
use windows::Win32::UI::Accessibility::{IUIAutomation, IUIAutomation2, IUIAutomationCacheRequest, TreeScope};
use windows::core::Interface;

use crate::com::ensure_mta;

/// A call into a busy app gives up after this long instead of UI Automation's 20 s default.
pub(crate) const CALL_TIMEOUT: Duration = Duration::from_millis(500);

/// A UI Automation element of some app.
#[derive(Clone)]
pub(crate) struct Element(pub UIElement);

// SAFETY: every thread that uses UI Automation here joins the multithreaded apartment first
// (`ensure_mta`), and UI Automation's client objects made there are free-threaded proxies
// that any thread of the apartment may call.
unsafe impl Send for Element {}
// SAFETY: as above; the proxy serializes its own calls.
unsafe impl Sync for Element {}

/// Runs `f` with this thread's UI Automation client, made on first use.
pub(crate) fn with_automation<R>(f: impl FnOnce(&UIAutomation) -> Option<R>) -> Option<R> {
    thread_local! {
        static AUTOMATION: Option<UIAutomation> = make_automation();
    }
    AUTOMATION.with(|automation| automation.as_ref().and_then(f))
}

fn make_automation() -> Option<UIAutomation> {
    ensure_mta();
    let automation = UIAutomation::new_direct().ok()?;
    set_call_timeout(&automation, CALL_TIMEOUT);
    Some(automation)
}

/// Caps how long each later call through `automation` waits for the other app.
pub(crate) fn set_call_timeout(automation: &UIAutomation, timeout: Duration) {
    let raw: &IUIAutomation = automation.as_ref();
    let Ok(timeouts) = raw.cast::<IUIAutomation2>() else {
        return;
    };
    let milliseconds = u32::try_from(timeout.as_millis()).unwrap_or(u32::MAX);
    // SAFETY: plain setters on a valid interface.
    unsafe {
        let _ = timeouts.SetConnectionTimeout(milliseconds);
        let _ = timeouts.SetTransactionTimeout(milliseconds);
    }
}

/// Properties read with every element in one round trip.
pub(crate) const PROPERTIES: [UIProperty; 8] = [
    UIProperty::ControlType,
    UIProperty::Name,
    UIProperty::IsPassword,
    UIProperty::IsEnabled,
    UIProperty::IsKeyboardFocusable,
    UIProperty::IsTextPatternAvailable,
    UIProperty::IsValuePatternAvailable,
    UIProperty::ValueIsReadOnly,
];

/// A cache request for [`PROPERTIES`], of the element alone or with its children.
pub(crate) fn cache_request(automation: &UIAutomation, with_children: bool) -> Option<UICacheRequest> {
    let request = automation.create_cache_request().ok()?;
    for property in PROPERTIES {
        request.add_property(property).ok()?;
    }
    // Element = 1, Children = 2; the wrapper's enum has no value for both.
    let scope = if with_children { TreeScope(3) } else { TreeScope(1) };
    let raw: &IUIAutomationCacheRequest = request.as_ref();
    // SAFETY: a valid request and a documented scope value.
    unsafe { raw.SetTreeScope(scope) }.ok()?;
    Some(request)
}

/// The cached facts about an element that the readers need.
#[derive(Debug, Default)]
pub(crate) struct Facts {
    pub control_type: Option<ControlType>,
    pub name: Option<String>,
    pub password: bool,
    pub enabled: bool,
    pub focusable: bool,
    pub has_text: bool,
    pub has_value: bool,
    pub read_only: bool,
}

/// Reads [`PROPERTIES`] from an element fetched with [`cache_request`].
pub(crate) fn facts(element: &UIElement) -> Facts {
    let flag = |property| {
        element
            .get_cached_property_value(property)
            .ok()
            .and_then(|value| TryInto::<bool>::try_into(&value).ok())
            .unwrap_or(false)
    };
    Facts {
        control_type: element.get_cached_control_type().ok(),
        name: element.get_cached_name().ok().filter(|name| !name.trim().is_empty()),
        password: flag(UIProperty::IsPassword),
        enabled: flag(UIProperty::IsEnabled),
        focusable: flag(UIProperty::IsKeyboardFocusable),
        has_text: flag(UIProperty::IsTextPatternAvailable),
        has_value: flag(UIProperty::IsValuePatternAvailable),
        read_only: flag(UIProperty::ValueIsReadOnly),
    }
}

/// The element takes typed text: an enabled field that is not a password field and whose
/// value is not read-only. Documents (Word, browsers' rich editors) count when they take
/// keyboard focus and expose their text.
pub(crate) fn is_editable(facts: &Facts) -> bool {
    if facts.password || !facts.enabled {
        return false;
    }
    let writable_value = facts.has_value && !facts.read_only;
    match facts.control_type {
        Some(ControlType::Edit) => !facts.has_value || !facts.read_only,
        Some(ControlType::Document) => writable_value || (facts.has_text && facts.focusable),
        _ => writable_value && facts.has_text,
    }
}
