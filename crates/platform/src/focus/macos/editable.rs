//! Whether an element takes typed text, and finding the text field behind a focused wrapper.
//! Ported from `FocusDetector.isEditable` and `editableElement`.

use super::ax::{self, Element, attr, role};

/// Roles and subroles that are text input by definition.
const EDITABLE_ROLES: [&str; 5] = ["AXTextField", "AXTextArea", "AXComboBox", "AXSearchField", "AXTextEntryArea"];

/// What the role alone says about an element.
#[derive(Debug, PartialEq, Eq)]
enum Verdict {
    Editable,
    NotEditable,
    /// Text-like but not a standard text role (web `contenteditable`, custom editors): editable
    /// if its value or selection can be set.
    IfSettable,
}

struct Facts<'a> {
    role: Option<&'a str>,
    subrole: Option<&'a str>,
    role_description: Option<&'a str>,
    enabled: Option<bool>,
    read_only: Option<bool>,
}

fn verdict(facts: &Facts) -> Verdict {
    let Facts { role, subrole, role_description, enabled, read_only } = *facts;
    if role == Some(role::SECURE_TEXT_FIELD) || subrole == Some(role::SECURE_TEXT_FIELD) {
        return Verdict::NotEditable;
    }
    if enabled == Some(false) || read_only == Some(true) {
        return Verdict::NotEditable;
    }
    if [role, subrole].into_iter().flatten().any(|name| EDITABLE_ROLES.contains(&name)) {
        return Verdict::Editable;
    }
    // Chrome and other browsers surface contenteditable as a generic role whose description
    // reads "text entry area". A settable value alone is not enough: sliders have one too.
    if [role, subrole, role_description].into_iter().flatten().any(text_like) {
        Verdict::IfSettable
    } else {
        Verdict::NotEditable
    }
}

fn text_like(value: &str) -> bool {
    let value = value.to_lowercase();
    ["text", "search", "editable"].iter().any(|word| value.contains(word))
}

/// `element` takes typed text now.
pub(crate) fn is_editable_element(element: &Element) -> bool {
    let names = [attr::ROLE, attr::SUBROLE, attr::ROLE_DESCRIPTION, attr::ENABLED, attr::READ_ONLY];
    let Some(values) = element.batch(&names) else {
        return false;
    };
    let text = |i: usize| values[i].as_deref().and_then(ax::string);
    let flag = |i: usize| values[i].as_deref().and_then(ax::boolean);
    let (role, subrole, role_description) = (text(0), text(1), text(2));
    let facts = Facts {
        role: role.as_deref(),
        subrole: subrole.as_deref(),
        role_description: role_description.as_deref(),
        enabled: flag(3),
        read_only: flag(4),
    };
    match verdict(&facts) {
        Verdict::Editable => true,
        Verdict::NotEditable => false,
        Verdict::IfSettable => element.is_settable(attr::VALUE) || element.is_settable(attr::SELECTED_TEXT),
    }
}

/// The text field `element` is or stands for. Web apps often focus a wrapper and expose the
/// field as an ancestor or active element; the search stays two steps deep so it never picks
/// an unrelated field elsewhere on the page.
pub(super) fn editable_within(element: &Element) -> Option<Element> {
    search(element, 0)
}

fn search(element: &Element, depth: usize) -> Option<Element> {
    if is_editable_element(element) {
        return Some(element.clone());
    }
    if depth >= 2 {
        return None;
    }
    ["AXEditableAncestor", "AXHighestEditableAncestor", "AXActiveElement"]
        .into_iter()
        .filter_map(|name| element.element(name))
        .find_map(|next| search(&next, depth + 1))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn facts(role: &'static str) -> Facts<'static> {
        Facts { role: Some(role), subrole: None, role_description: None, enabled: None, read_only: None }
    }

    #[test]
    fn standard_text_roles_are_editable() {
        assert_eq!(verdict(&facts("AXTextArea")), Verdict::Editable);
        let search = Facts { subrole: Some("AXSearchField"), ..facts("AXGroup") };
        assert_eq!(verdict(&search), Verdict::Editable);
    }

    #[test]
    fn password_disabled_and_read_only_fields_are_not() {
        assert_eq!(verdict(&facts("AXSecureTextField")), Verdict::NotEditable);
        let secure_subrole = Facts { subrole: Some("AXSecureTextField"), ..facts("AXTextField") };
        assert_eq!(verdict(&secure_subrole), Verdict::NotEditable);
        assert_eq!(verdict(&Facts { enabled: Some(false), ..facts("AXTextField") }), Verdict::NotEditable);
        assert_eq!(verdict(&Facts { read_only: Some(true), ..facts("AXTextArea") }), Verdict::NotEditable);
    }

    #[test]
    fn web_text_entry_areas_need_a_settable_value() {
        let web = Facts { role_description: Some("text entry area"), ..facts("AXGroup") };
        assert_eq!(verdict(&web), Verdict::IfSettable);
    }

    #[test]
    fn other_controls_are_not_editable() {
        assert_eq!(verdict(&facts("AXSlider")), Verdict::NotEditable);
        assert_eq!(verdict(&facts("AXButton")), Verdict::NotEditable);
    }
}
