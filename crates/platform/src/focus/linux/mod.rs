//! Linux: AT-SPI over D-Bus, the same on X11 and Wayland.
//!
//! GTK and Qt apps expose their widgets once accessibility is on (GNOME and KDE run the bus
//! by default). Chromium and Electron apps expose an empty tree unless a screen reader or
//! `--force-renderer-accessibility` turned it on; then no element is found, the app may not
//! be found either, and the target is "whatever has focus" (pid 0), which still gets the paste.
//! Wayland gives no other way to learn which window is in front.

mod app;
pub(crate) mod bus;
mod text;
mod window;

use std::time::{Duration, Instant};

use atspi::proxy::accessible::AccessibleProxyBlocking;
use atspi::proxy::collection::CollectionProxyBlocking;
use atspi::{MatchType, ObjectMatchRule, SortOrder, State};
use zbus::blocking::Connection;

use super::{FocusTarget, FocusedText, Reach, Selected, WindowRead};
use bus::Node;

/// Looking for the active window gives up after this long (many apps, one of them busy).
const SEARCH_BUDGET: Duration = Duration::from_millis(300);

/// The active window and the focused element in it.
#[derive(Clone)]
pub(crate) struct Handle {
    pub window: Option<Node>,
    pub element: Option<Node>,
}

pub(super) fn focused_target() -> Option<FocusTarget> {
    Some(find_focus().unwrap_or_else(|| FocusTarget {
        app_id: String::new(),
        app_name: None,
        pid: 0,
        editable: false,
        handle: Handle { window: None, element: None },
    }))
}

pub(super) fn snapshot(target: &FocusTarget) -> FocusedText {
    let (Some(connection), Some(element)) = (bus::connection(), &target.handle.element) else {
        return FocusedText::default();
    };
    text::snapshot(&connection, element)
}

pub(super) fn selected(target: &FocusTarget, limit: usize) -> Selected {
    match (bus::connection(), &target.handle.element) {
        (Some(connection), Some(element)) => text::selected(&connection, element, limit),
        _ => Selected::Unknown,
    }
}

pub(super) fn text_around_cursor(target: &FocusTarget, reach: Reach) -> Option<(String, String)> {
    text::around_cursor(&bus::connection()?, target.handle.element.as_ref()?, reach)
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
    let (Some(connection), Some(element)) = (bus::connection(), &target.handle.element) else {
        return false;
    };
    text::is_editable(&connection, element)
}

/// The app whose window is active, and the focused element in that window.
fn find_focus() -> Option<FocusTarget> {
    let connection = bus::connection()?;
    let started = Instant::now();
    let desktop: AccessibleProxyBlocking = bus::proxy(&connection, &Node::desktop())?;
    for app in desktop.get_children().ok()?.iter().filter_map(Node::from_ref) {
        if started.elapsed() > SEARCH_BUDGET {
            break;
        }
        let Some(window) = active_window(&connection, &app) else {
            continue;
        };
        let element = focused_in(&connection, &window);
        let editable = element.as_ref().is_some_and(|element| text::is_editable(&connection, element));
        let pid = bus::pid(&connection, &app.bus);
        let accessible_name = bus::proxy::<AccessibleProxyBlocking>(&connection, &app).and_then(|app| app.name().ok());
        let (app_id, app_name) = app::names(pid, accessible_name);
        return Some(FocusTarget {
            app_id,
            app_name,
            pid: pid.unwrap_or(0),
            editable,
            handle: Handle { window: Some(window), element },
        });
    }
    None
}

fn active_window(connection: &Connection, app: &Node) -> Option<Node> {
    let app: AccessibleProxyBlocking = bus::proxy(connection, app)?;
    app.get_children().ok()?.iter().filter_map(Node::from_ref).find(|window| {
        bus::proxy::<AccessibleProxyBlocking>(connection, window)
            .and_then(|window| window.get_state().ok())
            .is_some_and(|state| state.contains(State::Active))
    })
}

/// One call: the window's Collection interface finds the focused descendant.
fn focused_in(connection: &Connection, window: &Node) -> Option<Node> {
    let collection: CollectionProxyBlocking = bus::proxy(connection, window)?;
    let rule = ObjectMatchRule::builder().states([State::Focused], MatchType::All).build();
    let found = collection.get_matches(rule, SortOrder::Canonical, 1, false).ok()?;
    found.first().and_then(Node::from_ref)
}
