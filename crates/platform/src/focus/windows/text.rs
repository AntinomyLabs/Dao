//! Text of the focused field through the Text pattern: the selection, the part on screen, and
//! around the cursor. Each read asks for at most one character more than its limit, so a long
//! document is never copied just to be dropped.

use uiautomation::UIElement;
use uiautomation::patterns::{UITextPattern, UITextRange};
use uiautomation::types::{TextPatternRangeEndpoint as End, TextUnit};
use windows::Win32::UI::Accessibility::IUIAutomationTextRange;

use super::super::{FocusedText, Reach, SELECTED_LIMIT, Selected, VISIBLE_LIMIT};

pub(super) fn snapshot(element: &UIElement) -> FocusedText {
    if element.is_password().unwrap_or(false) {
        return FocusedText { is_secure: true, ..FocusedText::default() };
    }
    let Ok(pattern) = element.get_pattern::<UITextPattern>() else {
        return FocusedText::default();
    };
    let selected = pattern
        .get_selection()
        .ok()
        .and_then(|ranges| ranges.into_iter().next())
        .and_then(|range| read(&range, SELECTED_LIMIT));
    FocusedText { is_secure: false, selected, visible: visible_text(&pattern, VISIBLE_LIMIT) }
}

pub(super) fn selected(element: &UIElement, limit: usize) -> Selected {
    if element.is_password().unwrap_or(false) {
        return Selected::Secure;
    }
    let range = element
        .get_pattern::<UITextPattern>()
        .and_then(|pattern| pattern.get_selection())
        .ok()
        .and_then(|ranges| ranges.into_iter().next());
    let most = limit * 2;
    match range.and_then(|range| range.get_text(most as i32 + 1).ok()) {
        Some(text) if text.encode_utf16().count() > most => Selected::TooLong,
        Some(text) => Selected::of(text),
        None => Selected::Unknown,
    }
}

pub(super) fn around_cursor(element: &UIElement, reach: Reach) -> Option<(String, String)> {
    if element.is_password().unwrap_or(true) {
        return None;
    }
    let pattern = element.get_pattern::<UITextPattern>().ok()?;
    let selection = pattern.get_selection().ok()?.into_iter().next()?;

    let before = copy(&selection)?;
    before.move_endpoint_by_range(End::End, &selection, End::Start).ok()?;
    before.move_endpoint_by_unit(End::Start, TextUnit::Character, -(reach.before as i32)).ok()?;
    let after = copy(&selection)?;
    after.move_endpoint_by_range(End::Start, &selection, End::End).ok()?;
    after.move_endpoint_by_unit(End::End, TextUnit::Character, reach.after as i32).ok()?;

    let before = before.get_text(reach.before as i32 * 2).ok()?;
    let after = after.get_text(reach.after as i32 * 2).unwrap_or_default();
    Some((before, after))
}

/// The text on screen in a text-pattern element, within `limit` UTF-16 units.
pub(super) fn visible_text(pattern: &UITextPattern, limit: usize) -> Option<String> {
    let mut text = String::new();
    for range in pattern.get_visible_ranges().ok()? {
        text.push_str(&read(&range, limit)?);
        if text.encode_utf16().count() > limit {
            return None;
        }
    }
    (!text.trim().is_empty()).then_some(text)
}

/// The text of `range` if it is not blank and within `limit` UTF-16 units.
fn read(range: &UITextRange, limit: usize) -> Option<String> {
    let text = range.get_text(limit as i32 + 1).ok()?;
    (!text.trim().is_empty() && text.encode_utf16().count() <= limit).then_some(text)
}

fn copy(range: &UITextRange) -> Option<UITextRange> {
    let raw: &IUIAutomationTextRange = range.as_ref();
    // SAFETY: cloning a valid range returns a new, independent range.
    unsafe { raw.Clone() }.ok().map(UITextRange::from)
}
