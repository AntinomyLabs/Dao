//! Text of the focused window, for the spelling pass and the "front window" opt-in.
//! Ported from `AXWindowTextReader`: one batched round trip per element.

use std::thread;
use std::time::{Duration, Instant};

use super::super::walk::{Limits, Node, collect_texts};
use super::super::{FocusTarget, WindowRead};
use super::ax::{self, Element, attr, role};
use super::text::visible_text;
use super::web_content;

/// Elements whose text is worth reading.
const TEXT_ROLES: [&str; 6] = ["AXStaticText", "AXTextArea", "AXTextField", "AXHeading", "AXLink", "AXCell"];
/// Window chrome, skipped with everything inside it.
const CHROME_ROLES: [&str; 5] = ["AXToolbar", "AXMenuBar", "AXMenu", "AXMenuButton", "AXTabGroup"];
/// Read together in one round trip. The value is fetched on its own, after the length is
/// known, so a huge document is never copied just to be clipped.
const BATCH: [&str; 6] =
    [attr::ROLE, attr::SUBROLE, attr::TITLE, attr::DESCRIPTION, attr::NUMBER_OF_CHARACTERS, attr::CHILDREN];
/// No call waits less than this, even at the very end of the budget.
const MIN_CALL_TIMEOUT: Duration = Duration::from_millis(10);
/// Between two reads of a window that is still being built.
const AGAIN_AFTER: Duration = Duration::from_millis(250);

/// Reads the window; one still being built again and again, until it stops growing or nobody is
/// waiting any more. The last read has the most in it.
pub(super) fn read(target: &FocusTarget, keep_waiting: &dyn Fn() -> bool) -> WindowRead {
    let mut last = read_once(target);
    while web_content::is_growing(target.pid) && keep_waiting() {
        thread::sleep(AGAIN_AFTER);
        if !keep_waiting() && !last.texts.is_empty() {
            break; // good enough, and wanted now
        }
        let next = read_once(target);
        let settled = !next.texts.is_empty() && next.visited <= last.visited;
        last = next;
        if settled {
            break;
        }
    }
    last
}

fn read_once(target: &FocusTarget) -> WindowRead {
    let Some(window) = window_of(target) else {
        return WindowRead::default();
    };
    let title = window.string(attr::TITLE);
    let limits = Limits::default();
    let started = Instant::now();
    let collected = collect_texts(
        window,
        &limits,
        || started.elapsed(),
        |element| {
            // A hung app must not hold the walk past its budget.
            let left = limits.time_budget.saturating_sub(started.elapsed());
            element.set_timeout(left.max(MIN_CALL_TIMEOUT));
            node(element, &limits)
        },
    );
    WindowRead { title, texts: collected.texts, visited: collected.visited, stopped_early: collected.stopped_early }
}

/// The window of the focused element, else the app's focused window.
fn window_of(target: &FocusTarget) -> Option<Element> {
    target
        .handle
        .element
        .as_ref()
        .and_then(|element| element.element(attr::WINDOW))
        .or_else(|| Element::application(target.pid).element(attr::FOCUSED_WINDOW))
}

fn node(element: &Element, limits: &Limits) -> Option<Node<Element>> {
    let values = element.batch(&BATCH)?;
    let [role, subrole, title, description, length, children] = <[_; 6]>::try_from(values).ok()?;
    let role = role.as_deref().and_then(ax::string);
    let subrole = subrole.as_deref().and_then(ax::string);

    let mut node = Node {
        secure: [&role, &subrole].iter().any(|name| name.as_deref() == Some(role::SECURE_TEXT_FIELD)),
        chrome: role.as_deref().is_some_and(|role| CHROME_ROLES.contains(&role)),
        texts: Vec::new(),
        children: children.as_deref().map(ax::elements).unwrap_or_default(),
    };
    let Some(role) = role.filter(|role| TEXT_ROLES.contains(&role.as_str())) else {
        return Some(node);
    };
    if node.secure {
        return Some(node);
    }
    node.texts.extend([title, description].into_iter().flatten().filter_map(|value| ax::string(&value)));
    let length = length.as_deref().and_then(ax::count).unwrap_or(0);
    let text = if role == role::STATIC_TEXT || length <= limits.max_element_chars {
        element.string(attr::VALUE)
    } else {
        // Long editors: only the part on screen.
        visible_text(element)
    };
    node.texts.extend(text);
    Some(node)
}
