//! The AT-SPI accessibility bus: one shared connection, proxies that fetch nothing extra, and
//! the process behind a bus name.

use std::sync::{Mutex, PoisonError};
use std::time::Duration;

use atspi::ObjectRefOwned;
use atspi::proxy::bus::BusProxyBlocking;
use zbus::blocking::Connection;
use zbus::blocking::fdo::DBusProxy;
use zbus::names::BusName;
use zbus::proxy::{CacheProperties, Defaults};

/// A call into a busy app gives up after this long instead of D-Bus's 25 s default.
const CALL_TIMEOUT: Duration = Duration::from_millis(500);
/// Calls made while walking a window give up sooner, so the walk keeps to its budget.
const WALK_CALL_TIMEOUT: Duration = Duration::from_millis(100);

/// An object on the accessibility bus: its app's bus name and its object path.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Node {
    pub bus: String,
    pub path: String,
}

impl Node {
    /// The desktop: its children are the accessible apps.
    pub fn desktop() -> Node {
        Node { bus: "org.a11y.atspi.Registry".into(), path: "/org/a11y/atspi/accessible/root".into() }
    }

    /// `None` for the null reference apps use for "no object".
    pub fn from_ref(object: &ObjectRefOwned) -> Option<Node> {
        if object.is_null() {
            return None;
        }
        Some(Node { bus: object.name_as_str()?.to_owned(), path: object.path_as_str().to_owned() })
    }
}

/// The accessibility bus for quick calls.
pub(crate) fn connection() -> Option<Connection> {
    static BUS: Mutex<Option<Connection>> = Mutex::new(None);
    cached(&BUS, CALL_TIMEOUT)
}

/// The accessibility bus for the many calls of a window walk.
pub(crate) fn walk_connection() -> Option<Connection> {
    static BUS: Mutex<Option<Connection>> = Mutex::new(None);
    cached(&BUS, WALK_CALL_TIMEOUT)
}

/// Connects on first use, and again later if the bus was not up yet.
fn cached(slot: &Mutex<Option<Connection>>, timeout: Duration) -> Option<Connection> {
    let mut slot = slot.lock().unwrap_or_else(PoisonError::into_inner);
    if slot.is_none() {
        *slot = connect(timeout);
    }
    slot.clone()
}

fn connect(timeout: Duration) -> Option<Connection> {
    // Set when the session runs its accessibility bus somewhere unusual (and in sandboxes).
    let address = match std::env::var("AT_SPI_BUS_ADDRESS") {
        Ok(address) if !address.is_empty() => address,
        _ => {
            let session = Connection::session().ok()?;
            BusProxyBlocking::new(&session).ok()?.get_address().ok()?
        }
    };
    zbus::blocking::connection::Builder::address(address.as_str()).ok()?.method_timeout(timeout).build().ok()
}

/// A proxy of interface `P` for `node`. Properties are not cached, which saves a round trip
/// per proxy and a signal subscription.
pub(crate) fn proxy<P>(connection: &Connection, node: &Node) -> Option<P>
where
    P: Defaults + From<zbus::Proxy<'static>>,
{
    zbus::blocking::proxy::Builder::<P>::new(connection)
        .destination(node.bus.clone())
        .ok()?
        .path(node.path.clone())
        .ok()?
        .cache_properties(CacheProperties::No)
        .build()
        .ok()
}

/// The process that owns `bus_name` on the accessibility bus.
pub(crate) fn pid(connection: &Connection, bus_name: &str) -> Option<u32> {
    let name = BusName::try_from(bus_name).ok()?;
    DBusProxy::new(connection).ok()?.get_connection_unix_process_id(name).ok()
}
