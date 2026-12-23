//! Linux: a name on the session's D-Bus, which one process has at a time and loses when it ends.
//! It is asked to show itself the way desktops ask any app (`org.freedesktop.Application`).

use std::collections::HashMap;
use std::time::Duration;

use zbus::blocking::{Connection, connection};
use zbus::fdo::RequestNameFlags;
use zbus::zvariant::{OwnedValue, Value};

/// Not the app's id itself, which GTK would claim for a window of that id.
const NAME: &str = "com.aetherallan.dao.SingleInstance";
const PATH: &str = "/com/aetherallan/dao";
const INTERFACE: &str = "org.freedesktop.Application";
/// The other one may hang; this one ends either way.
const PATIENCE: Duration = Duration::from_secs(2);

/// `None` without a session bus: 道 then runs without knowing of others.
pub(super) struct Claim(Option<Connection>);

/// The bus on which the one that runs already has the name.
pub(super) struct Other(Connection);

pub(super) fn claim() -> Result<Claim, Other> {
    let bus = connection::Builder::session().and_then(|bus| bus.method_timeout(PATIENCE).build());
    let Ok(bus) = bus else { return Ok(Claim(None)) };
    match bus.request_name_with_flags(NAME, RequestNameFlags::DoNotQueue.into()) {
        Err(zbus::Error::NameTaken) => Err(Other(bus)),
        _ => Ok(Claim(Some(bus))),
    }
}

impl Other {
    pub fn show(self) {
        let nothing_more_to_say: HashMap<&str, Value<'_>> = HashMap::new();
        let _ = self.0.call_method(Some(NAME), PATH, Some(INTERFACE), "Activate", &nothing_more_to_say);
    }
}

struct Application {
    show: Box<dyn Fn() + Send + Sync>,
}

#[zbus::interface(name = "org.freedesktop.Application")]
impl Application {
    fn activate(&self, _platform_data: HashMap<String, OwnedValue>) {
        (self.show)();
    }
}

impl Claim {
    pub fn when_opened_again(self, show: impl Fn() + Send + Sync + 'static) {
        let Some(bus) = self.0 else { return };
        if let Err(error) = bus.object_server().at(PATH, Application { show: Box::new(show) }) {
            log::warn!("道 will not show itself when opened again: {error}");
        }
        // The name goes with the connection, so that stays for the whole run.
        std::mem::forget(bus);
    }
}
