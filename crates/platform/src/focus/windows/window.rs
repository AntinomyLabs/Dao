//! Text of the foreground window. Each element's children come back with their properties in
//! one cached round trip, so the walk costs about one call per element.

use std::time::{Duration, Instant};

use uiautomation::UIElement;
use uiautomation::core::UICacheRequest;
use uiautomation::patterns::UITextPattern;
use uiautomation::types::{ControlType, Handle, UIProperty};
use windows::Win32::Foundation::HWND;

use super::super::walk::{Limits, Node, clip, collect_texts};
use super::super::{FocusTarget, WindowRead};
use super::text::visible_text;
use super::uia::{Facts, cache_request, facts, set_call_timeout, with_automation};

/// Elements whose text is worth reading.
const TEXT_TYPES: [ControlType; 6] = [
    ControlType::Text,
    ControlType::Edit,
    ControlType::Document,
    ControlType::Hyperlink,
    ControlType::DataItem,
    ControlType::ListItem,
];
/// Window chrome, skipped with everything inside it.
const CHROME_TYPES: [ControlType; 6] = [
    ControlType::ToolBar,
    ControlType::MenuBar,
    ControlType::Menu,
    ControlType::Tab,
    ControlType::TitleBar,
    ControlType::ScrollBar,
];
/// No call waits less than this, even at the very end of the budget.
const MIN_CALL_TIMEOUT: Duration = Duration::from_millis(10);

pub(super) fn read(target: &FocusTarget) -> WindowRead {
    with_automation(|automation| {
        let request = cache_request(automation, true)?;
        let window = HWND(target.handle.window as *mut _);
        let root = automation.element_from_handle_build_cache(Handle::from(window), &request).ok()?;
        let title = root.get_cached_name().ok().filter(|title| !title.trim().is_empty());
        let limits = Limits::default();
        let started = Instant::now();
        let collected = collect_texts(
            root,
            &limits,
            || started.elapsed(),
            |element| {
                // A hung app must not hold the walk past its budget.
                let left = limits.time_budget.saturating_sub(started.elapsed());
                set_call_timeout(automation, left.max(MIN_CALL_TIMEOUT));
                Some(node(element, &request, &limits))
            },
        );
        set_call_timeout(automation, super::uia::CALL_TIMEOUT);
        Some(WindowRead {
            title,
            texts: collected.texts,
            visited: collected.visited,
            stopped_early: collected.stopped_early,
        })
    })
    .unwrap_or_default()
}

/// `element` came with its properties cached (as a child of the previous one, or the root).
fn node(element: &UIElement, request: &UICacheRequest, limits: &Limits) -> Node<UIElement> {
    let facts = facts(element);
    let mut node = Node {
        secure: facts.password,
        chrome: facts.control_type.is_some_and(|kind| CHROME_TYPES.contains(&kind)),
        ..Node::default()
    };
    if node.secure || node.chrome {
        return node;
    }
    node.children =
        element.build_updated_cache(request).and_then(|fresh| fresh.get_cached_children()).unwrap_or_default();
    let Some(kind) = facts.control_type.filter(|kind| TEXT_TYPES.contains(kind)) else {
        return node;
    };
    node.texts.extend(facts.name.clone());
    if matches!(kind, ControlType::Edit | ControlType::Document) {
        node.texts.extend(field_text(element, &facts, limits.max_element_chars));
    }
    node
}

/// A field's text: all of it when short, else the part on screen.
fn field_text(element: &UIElement, facts: &Facts, limit: usize) -> Option<String> {
    if facts.has_text {
        let pattern = element.get_pattern::<UITextPattern>().ok()?;
        let whole = pattern.get_document_range().ok()?.get_text(limit as i32 + 1).ok()?;
        if whole.encode_utf16().count() <= limit {
            return Some(whole);
        }
        return visible_text(&pattern, limit);
    }
    if facts.has_value {
        let value = element.get_property_value(UIProperty::ValueValue).ok()?;
        let value: String = (&value).try_into().ok()?;
        return Some(clip(&value, limit).to_owned());
    }
    None
}
