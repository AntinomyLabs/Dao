//! The one HTTP client every request goes through. It keeps connections open between requests:
//! the Swift app found a fresh TLS handshake per dictation too slow. [`warm`] opens them early.

use std::collections::BTreeMap;
use std::sync::{Mutex, OnceLock, PoisonError};
use std::thread;
use std::time::{Duration, Instant};

use reqwest::Url;
use reqwest::blocking::{Client, RequestBuilder};

use crate::failure::Failure;

/// The name services see: in the user agent, and in OpenRouter's list of apps.
pub(crate) const APP_NAME: &str = "Dao";

/// A connection warmed this recently is taken to be still open.
const WARM_INTERVAL: Duration = Duration::from_secs(20);

pub(crate) fn client() -> &'static Client {
    static CLIENT: OnceLock<Client> = OnceLock::new();
    CLIENT.get_or_init(|| {
        Client::builder()
            .user_agent(concat!("Dao/", env!("CARGO_PKG_VERSION")))
            .connect_timeout(Duration::from_secs(5))
            // Uploads on a new connection start slowly: recognition took 0.4 s longer on one. So
            // it is kept for the next dictation, which mostly comes within minutes.
            .pool_idle_timeout(Duration::from_secs(15 * 60))
            // It can die without a word when the network changes or the computer sleeps. Pings
            // find out, so the next request opens a new one instead of waiting on it.
            .http2_keep_alive_interval(Duration::from_secs(4))
            .http2_keep_alive_timeout(Duration::from_secs(3))
            .http2_keep_alive_while_idle(true)
            .build()
            .expect("the HTTP client could not start its TLS backend")
    })
}

/// Sends a request and returns the body of a successful answer. Logs the host, the status and
/// the time taken, never the content.
pub(crate) fn send(request: RequestBuilder) -> Result<Vec<u8>, Failure> {
    let started = Instant::now();
    let fail = |error: reqwest::Error| {
        let failure = Failure::from_transport(&error);
        let host = error.url().and_then(Url::host_str).unwrap_or("?");
        log::warn!("{host}: {failure} after {} ms", started.elapsed().as_millis());
        failure
    };
    let response = request.send().map_err(fail)?;
    let status = response.status().as_u16();
    let host = response.url().host_str().unwrap_or("?").to_owned();
    let body = response.bytes().map_err(fail)?;
    log::info!("{host}: HTTP {status} in {} ms, {} bytes", started.elapsed().as_millis(), body.len());
    if !(200..300).contains(&status) {
        return Err(Failure::from_status(status, &body));
    }
    Ok(body.into())
}

/// Opens a connection to the server of `url` in the background, so the request sent when the
/// user stops speaking does not wait for a handshake. Call it when recording starts, with the
/// address of each service the dictation will use. At most once per server every 20 seconds.
pub fn warm(url: &str) {
    static WARMED: Mutex<BTreeMap<String, Instant>> = Mutex::new(BTreeMap::new());
    let Some(origin) = origin(url) else { return };
    let mut warmed = WARMED.lock().unwrap_or_else(PoisonError::into_inner);
    if !due(&mut warmed, &origin, Instant::now()) {
        return;
    }
    drop(warmed);
    let spawned = thread::Builder::new().name("warm-connection".into()).spawn(move || {
        // A HEAD on the root: no key, no body, and any answer will do.
        let _ = send(client().head(format!("{origin}/")).timeout(Duration::from_secs(5)));
    });
    if let Err(error) = spawned {
        log::warn!("could not start a thread to warm a connection: {error}");
    }
}

/// Scheme, host and port: what a pooled connection is kept under.
fn origin(url: &str) -> Option<String> {
    let url = Url::parse(url).ok()?;
    url.host_str()?;
    Some(url.origin().ascii_serialization())
}

/// Whether `origin` was not warmed within the last interval; if so, records it as warmed now.
fn due(warmed: &mut BTreeMap<String, Instant>, origin: &str, now: Instant) -> bool {
    if warmed.get(origin).is_some_and(|&at| now.duration_since(at) < WARM_INTERVAL) {
        return false;
    }
    warmed.insert(origin.to_owned(), now);
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn origin_keeps_scheme_host_and_port() {
        let origin = |url| super::origin(url);
        assert_eq!(origin("https://api.openai.com/v1/audio/transcriptions").as_deref(), Some("https://api.openai.com"));
        assert_eq!(origin("http://localhost:11434/v1").as_deref(), Some("http://localhost:11434"));
        assert_eq!(origin("not a url"), None);
    }

    #[test]
    fn each_server_is_warmed_at_most_once_per_interval() {
        let mut warmed = BTreeMap::new();
        let start = Instant::now();
        assert!(due(&mut warmed, "https://openrouter.ai", start));
        assert!(!due(&mut warmed, "https://openrouter.ai", start + Duration::from_secs(5)));
        assert!(
            due(&mut warmed, "https://api.deepseek.com", start + Duration::from_secs(5)),
            "other servers are separate"
        );
        assert!(due(&mut warmed, "https://openrouter.ai", start + WARM_INTERVAL));
    }
}
