//! Text of the active window, walked through AT-SPI with short call timeouts.

use std::time::Instant;

use atspi::Role;
use atspi::proxy::accessible::AccessibleProxyBlocking;
use atspi::proxy::text::TextProxyBlocking;
use zbus::blocking::Connection;

use super::super::walk::{Limits, Node as WalkNode, collect_texts};
use super::super::{FocusTarget, WindowRead};
use super::bus::{self, Node};

/// Elements whose text is worth reading.
const TEXT_ROLES: [Role; 11] = [
    Role::Label,
    Role::Static,
    Role::Text,
    Role::Paragraph,
    Role::Heading,
    Role::Link,
    Role::TableCell,
    Role::Entry,
    Role::ListItem,
    Role::Caption,
    Role::Terminal,
];
/// Window chrome, skipped with everything inside it.
const CHROME_ROLES: [Role; 5] = [Role::ToolBar, Role::MenuBar, Role::Menu, Role::PopupMenu, Role::PageTabList];

pub(super) fn read(target: &FocusTarget) -> WindowRead {
    let (Some(connection), Some(window)) = (bus::walk_connection(), &target.handle.window) else {
        return WindowRead::default();
    };
    let title = bus::proxy::<AccessibleProxyBlocking>(&connection, window)
        .and_then(|window| window.name().ok())
        .filter(|title| !title.trim().is_empty());
    let limits = Limits::default();
    let started = Instant::now();
    let collected =
        collect_texts(window.clone(), &limits, || started.elapsed(), |element| node(&connection, element, &limits));
    WindowRead { title, texts: collected.texts, visited: collected.visited, stopped_early: collected.stopped_early }
}

fn node(connection: &Connection, element: &Node, limits: &Limits) -> Option<WalkNode<Node>> {
    let accessible: AccessibleProxyBlocking = bus::proxy(connection, element)?;
    let role = accessible.get_role().ok()?;
    let mut node =
        WalkNode { secure: role == Role::PasswordText, chrome: CHROME_ROLES.contains(&role), ..WalkNode::default() };
    if node.secure || node.chrome {
        return Some(node);
    }
    node.children = accessible
        .get_children()
        .map(|children| children.iter().filter_map(Node::from_ref).collect())
        .unwrap_or_default();
    if !TEXT_ROLES.contains(&role) {
        return Some(node);
    }
    node.texts.extend(accessible.name().ok());
    // Short text only: AT-SPI cannot say cheaply which part of a long one is on screen.
    if let Some(text) = bus::proxy::<TextProxyBlocking>(connection, element)
        && let Ok(length) = text.character_count()
        && length > 0
        && usize::try_from(length).is_ok_and(|length| length <= limits.max_element_chars)
        && let Ok(value) = text.get_text(0, length)
    {
        node.texts.push(value);
    }
    Some(node)
}
