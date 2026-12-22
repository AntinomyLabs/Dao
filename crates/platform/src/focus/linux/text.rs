//! Text of the focused field through AT-SPI's Text interface. Offsets count characters, and
//! lengths are checked before any text is fetched.

use atspi::proxy::accessible::AccessibleProxyBlocking;
use atspi::proxy::text::TextProxyBlocking;
use atspi::{Role, State};
use zbus::blocking::Connection;

use super::super::cursor::ranges_around;
use super::super::{FocusedText, Reach, SELECTED_LIMIT, Selected, VISIBLE_LIMIT};
use super::bus::{self, Node};

pub(super) fn is_editable(connection: &Connection, node: &Node) -> bool {
    let Some(element) = bus::proxy::<AccessibleProxyBlocking>(connection, node) else {
        return false;
    };
    let (Ok(role), Ok(state)) = (element.get_role(), element.get_state()) else {
        return false;
    };
    role != Role::PasswordText
        && state.contains(State::Editable)
        && (state.contains(State::Enabled) || state.contains(State::Sensitive))
        && !state.contains(State::ReadOnly)
}

pub(super) fn snapshot(connection: &Connection, node: &Node) -> FocusedText {
    if is_secure(connection, node) {
        return FocusedText { is_secure: true, ..FocusedText::default() };
    }
    let Some(text) = bus::proxy::<TextProxyBlocking>(connection, node) else {
        return FocusedText::default();
    };
    let selected = text
        .get_n_selections()
        .ok()
        .filter(|&count| count > 0)
        .and_then(|_| text.get_selection(0).ok())
        .and_then(|(start, end)| read(&text, start, end, SELECTED_LIMIT));
    // AT-SPI has no cheap "visible range"; a short field is all on screen anyway.
    let visible = text.character_count().ok().and_then(|length| read(&text, 0, length, VISIBLE_LIMIT));
    FocusedText { is_secure: false, selected, visible }
}

pub(super) fn selected(connection: &Connection, node: &Node, limit: usize) -> Selected {
    if is_secure(connection, node) {
        return Selected::Secure;
    }
    let Some(text) = bus::proxy::<TextProxyBlocking>(connection, node) else {
        return Selected::Unknown;
    };
    if text.get_n_selections().is_ok_and(|count| count <= 0) {
        return Selected::Nothing;
    }
    match text.get_selection(0) {
        Ok((start, end)) if usize::try_from(end - start).is_ok_and(|length| length > limit) => Selected::TooLong,
        Ok((start, end)) => text.get_text(start, end).map_or(Selected::Unknown, Selected::of),
        Err(_) => Selected::Unknown,
    }
}

pub(super) fn around_cursor(connection: &Connection, node: &Node, reach: Reach) -> Option<(String, String)> {
    if is_secure(connection, node) {
        return None;
    }
    let text = bus::proxy::<TextProxyBlocking>(connection, node)?;
    let caret = usize::try_from(text.caret_offset().ok()?).ok()?;
    let selection = match text.get_n_selections() {
        Ok(count) if count > 0 => text
            .get_selection(0)
            .ok()
            .and_then(|(start, end)| Some(usize::try_from(start).ok()?..usize::try_from(end).ok()?)),
        _ => None,
    }
    .unwrap_or(caret..caret);
    let length = text.character_count().ok().and_then(|length| usize::try_from(length).ok());
    let (before, after) = ranges_around(selection, length, reach);
    let get = |range: std::ops::Range<usize>| text.get_text(range.start as i32, range.end as i32).ok();
    let before = get(before)?;
    let after = if after.is_empty() { String::new() } else { get(after).unwrap_or_default() };
    Some((before, after))
}

/// Characters `start..end` when there are some and no more than `limit`.
fn read(text: &TextProxyBlocking, start: i32, end: i32, limit: usize) -> Option<String> {
    let length = usize::try_from(end - start).ok()?;
    if length == 0 || length > limit {
        return None;
    }
    text.get_text(start, end).ok().filter(|value| !value.trim().is_empty())
}

fn is_secure(connection: &Connection, node: &Node) -> bool {
    bus::proxy::<AccessibleProxyBlocking>(connection, node)
        .and_then(|element| element.get_role().ok())
        .is_some_and(|role| role == Role::PasswordText)
}
