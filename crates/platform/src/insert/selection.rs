//! The text the user has selected: reading it, and putting other text in its place.

use super::{InsertOutcome, insert_text, my_turn, paste, sys};
use crate::focus::{self, FocusTarget, Selected};

/// A longer selection, in characters, is not read: rewriting it would take a minute or more.
const LIMIT: usize = 6_000;

/// Text the user selected, and the field or page it is in.
#[derive(Clone, Debug)]
pub struct Selection {
    pub text: String,
    target: FocusTarget,
}

/// Why there is nothing to work on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NoSelection {
    /// Nothing is selected, or it is in a password field.
    Nothing,
    TooLong,
}

/// What is selected in `target`. Some milliseconds where the field can be read; where it cannot
/// (web pages, Electron apps, apps without accessibility), the app is asked to copy it and the
/// clipboard is put back, which takes up to half a second.
pub fn selection(target: &FocusTarget) -> Result<Selection, NoSelection> {
    let _turn = my_turn();
    read(target).map(|text| Selection { text, target: target.clone() })
}

/// Puts `text` in place of `selection` if that is still selected; else, and where text cannot be
/// changed, it goes to the clipboard (with `keep_without_field`, see [`insert_text`]).
pub fn replace_selection(selection: &Selection, text: &str, keep_without_field: bool) -> InsertOutcome {
    let target = &selection.target;
    if !target.editable && target.has_element() {
        return insert_text(text, None, keep_without_field, false);
    }
    // Pasted anywhere else, it would add to what is there, or replace something else.
    let is_still_selected = || {
        let now = focus::focused_target().filter(|now| now.pid == target.pid);
        now.is_some_and(|now| read(&now).is_ok_and(|text| text == selection.text))
    };
    paste(my_turn(), text, target, keep_without_field, false, &is_still_selected)
}

/// To be called in one's turn at the clipboard.
fn read(target: &FocusTarget) -> Result<String, NoSelection> {
    let text = match focus::selected(target, LIMIT) {
        Selected::Text(text) => text,
        Selected::Nothing | Selected::Secure => return Err(NoSelection::Nothing),
        Selected::TooLong => return Err(NoSelection::TooLong),
        Selected::Unknown => sys::copy_selection().unwrap_or_default(),
    };
    if text.trim().is_empty() {
        Err(NoSelection::Nothing)
    } else if text.chars().count() > LIMIT {
        Err(NoSelection::TooLong)
    } else {
        Ok(text)
    }
}
