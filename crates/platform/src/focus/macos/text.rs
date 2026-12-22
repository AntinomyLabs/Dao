//! Text of the focused field: the selection, the part on screen, and around the cursor.
//! Ported from `AXFocusedTextContextReader`. Sizes are checked before text is fetched where
//! the field says how long it is, so a large document never crosses over just to be dropped.

use std::ops::Range;

use super::super::cursor::ranges_around;
use super::super::{FocusedText, Reach, SELECTED_LIMIT, Selected, VISIBLE_LIMIT};
use super::ax::{Element, attr, role};

/// A field without range reads is read whole only up to this length, so a large document is
/// never copied just to keep a few hundred characters of it.
const WHOLE_FIELD_LIMIT: usize = 20_000;

pub(super) fn snapshot(element: &Element) -> FocusedText {
    if is_secure(element) {
        return FocusedText { is_secure: true, ..FocusedText::default() };
    }
    FocusedText { is_secure: false, selected: selected_text(element), visible: visible_text(element) }
}

pub(super) fn around_cursor(element: &Element, reach: Reach) -> Option<(String, String)> {
    if is_secure(element) {
        return None;
    }
    let selection = element.range(attr::SELECTED_TEXT_RANGE)?;
    let length = element.count(attr::NUMBER_OF_CHARACTERS);
    let (before, after) = ranges_around(selection, length, reach);

    if let Some(text_before) = element.string_for_range(before.clone()) {
        let text_after =
            if after.is_empty() { String::new() } else { element.string_for_range(after).unwrap_or_default() };
        return Some((text_before, text_after));
    }

    // Some editors do not answer range reads. Read the whole value only when the field is
    // small, so a large document is never pulled over just to keep a window of it.
    if length? > WHOLE_FIELD_LIMIT {
        return None;
    }
    let value = element.string(attr::VALUE)?;
    Some((utf16_slice(&value, before)?, utf16_slice(&value, after)?))
}

/// The part of a long text element that is on screen, within [`VISIBLE_LIMIT`].
pub(super) fn visible_text(element: &Element) -> Option<String> {
    let range = element.range(attr::VISIBLE_CHARACTER_RANGE).filter(|range| !range.is_empty())?;
    // UTF-16 units are never fewer than characters, so this bound is safe to check first.
    if range.len() > VISIBLE_LIMIT {
        return None;
    }
    element.string_for_range(range).filter(|text| !text.trim().is_empty())
}

fn selected_text(element: &Element) -> Option<String> {
    // A selection longer than this many UTF-16 units cannot be within the character limit.
    let too_long = SELECTED_LIMIT * 2;
    if element.range(attr::SELECTED_TEXT_RANGE).is_some_and(|range| range.is_empty() || range.len() > too_long) {
        return None;
    }
    let text = element.string(attr::SELECTED_TEXT)?;
    let chars = text.trim().chars().count();
    (chars > 0 && chars <= SELECTED_LIMIT).then_some(text)
}

/// The whole selection. Web content may leave out its line breaks and list marks here, so there
/// it counts as unknown: what the app copies has them (see `insert::selection`).
pub(super) fn selected(element: &Element, limit: usize) -> Selected {
    if is_secure(element) {
        return Selected::Secure;
    }
    if is_web_content(element) {
        return Selected::Unknown;
    }
    match element.range(attr::SELECTED_TEXT_RANGE) {
        Some(range) if range.is_empty() => return Selected::Nothing,
        Some(range) if range.len() > limit * 2 => return Selected::TooLong,
        _ => {}
    }
    element.string(attr::SELECTED_TEXT).filter(|text| !text.is_empty()).map_or(Selected::Unknown, Selected::of)
}

/// Browsers, Electron apps and web views describe each element's place in the page as well.
fn is_web_content(element: &Element) -> bool {
    element.copy(attr::DOM_CLASS_LIST).is_some()
}

pub(super) fn is_secure(element: &Element) -> bool {
    [attr::ROLE, attr::SUBROLE].into_iter().any(|name| element.string(name).as_deref() == Some(role::SECURE_TEXT_FIELD))
}

/// The UTF-16 range `range` of `text` (AX offsets count UTF-16 units), or `None` when it runs
/// past the end.
fn utf16_slice(text: &str, range: Range<usize>) -> Option<String> {
    let units: Vec<u16> = text.encode_utf16().collect();
    units.get(range).map(String::from_utf16_lossy)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn slices_in_utf16_units() {
        // "😀" is two UTF-16 units.
        assert_eq!(utf16_slice("a😀b", 1..3).as_deref(), Some("😀"));
        assert_eq!(utf16_slice("a😀b", 3..4).as_deref(), Some("b"));
        assert_eq!(utf16_slice("ab", 1..5), None);
    }
}
