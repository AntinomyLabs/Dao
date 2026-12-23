//! The HTTP clients every request goes through: one for the internet, one for this network. They
//! keep connections open between requests: the Swift app found a fresh TLS handshake per dictation
//! too slow. [`warm`] opens them early.

use std::collections::BTreeMap;
use std::error::Error;
use std::iter;
use std::sync::{Mutex, OnceLock, PoisonError};
use std::thread;
use std::time::{Duration, Instant};

use reqwest::Url;
use reqwest::blocking::{Client, ClientBuilder, RequestBuilder};
use reqwest::redirect::{Attempt, Policy};

use crate::address::{is_on_this_network, origin};
use crate::failure::Failure;

/// The name services see: in the user agent, and in OpenRouter's list of apps.
pub(crate) const APP_NAME: &str = "Dao";

/// A connection warmed this recently is taken to be still open.
const WARM_INTERVAL: Duration = Duration::from_secs(20);

/// A connection in use that says nothing for this long is asked whether it is still there. One
/// that was quiet for longer is asked as soon as it is used again.
const PING_AFTER: Duration = Duration::from_secs(4);
/// It is dead if it does not answer within this time.
const PING_PATIENCE: Duration = Duration::from_secs(3);
/// More redirects than any service needs.
const MAX_REDIRECTS: usize = 5;

pub(crate) fn get(url: &str) -> RequestBuilder {
    client(url).get(url)
}

pub(crate) fn post(url: &str) -> RequestBuilder {
    client(url).post(url)
}

fn client(url: &str) -> &'static Client {
    static INTERNET: OnceLock<Client> = OnceLock::new();
    static THIS_NETWORK: OnceLock<Client> = OnceLock::new();
    let on_this_network = is_on_this_network(url);
    let client = if on_this_network { &THIS_NETWORK } else { &INTERNET };
    client.get_or_init(|| {
        let builder = builder(PING_AFTER, PING_PATIENCE);
        // A proxy set in the environment (HTTP_PROXY) would get to read what must not leave here.
        let builder = if on_this_network { builder.no_proxy() } else { builder };
        builder.build().expect("the HTTP client could not start its TLS backend")
    })
}

fn builder(ping_after: Duration, ping_patience: Duration) -> ClientBuilder {
    Client::builder()
        .user_agent(concat!("Dao/", env!("CARGO_PKG_VERSION")))
        .connect_timeout(Duration::from_secs(5))
        .redirect(Policy::custom(
            |redirect| {
                if stays_on_server(&redirect) { redirect.follow() } else { redirect.stop() }
            },
        ))
        // Uploads on a new connection start slowly: recognition took 0.4 s longer on one. So
        // it is kept for the next dictation, which mostly comes within minutes.
        .pool_idle_timeout(Duration::from_secs(15 * 60))
        // It can die without a word when the network changes or the computer sleeps. A ping finds
        // out, and `send` then opens a new one. Not while idle, which would be 225 pings for each
        // connection kept: `warm` uses it at the start of a recording, so it is asked then.
        .http2_keep_alive_interval(ping_after)
        .http2_keep_alive_timeout(ping_patience)
        .http2_keep_alive_while_idle(false)
}

/// Another server must not get the text, whatever the one asked says: the user agreed to this one,
/// which may even be on their own network. A redirect there comes back as the answer.
fn stays_on_server(redirect: &Attempt<'_>) -> bool {
    let asked = redirect.previous();
    asked.len() <= MAX_REDIRECTS && asked.iter().all(|url| url.origin() == redirect.url().origin())
}

/// Sends a request and returns the body of a successful answer. Logs the host, the status and
/// the time taken, never the content.
pub(crate) fn send(request: RequestBuilder) -> Result<Vec<u8>, Failure> {
    let started = Instant::now();
    let again = request.try_clone();
    let log = |error: &reqwest::Error, what: &str| {
        let host = error.url().and_then(Url::host_str).unwrap_or("?");
        log::warn!("{host}: {what} after {} ms", started.elapsed().as_millis());
    };
    let answer = match (exchange(request), again) {
        (Err(error), Some(again)) if connection_lost(&error) => {
            log(&error, "connection lost, trying a new one");
            exchange(again)
        }
        (answer, _) => answer,
    };
    let Answer { host, status, body } = answer.map_err(|error| {
        let failure = Failure::from_transport(&error);
        log(&error, &failure.to_string());
        failure
    })?;
    log::info!("{host}: HTTP {status} in {} ms, {} bytes", started.elapsed().as_millis(), body.len());
    if !(200..300).contains(&status) {
        return Err(Failure::from_status(status, &body));
    }
    Ok(body)
}

struct Answer {
    host: String,
    status: u16,
    body: Vec<u8>,
}

fn exchange(request: RequestBuilder) -> reqwest::Result<Answer> {
    let response = request.send()?;
    let host = response.url().host_str().unwrap_or("?").to_owned();
    let status = response.status().as_u16();
    Ok(Answer { host, status, body: response.bytes()?.into() })
}

/// The connection broke, or did not answer a ping. Most likely it was kept from the last
/// dictation and died since; there is still time for a new one.
fn connection_lost(error: &reqwest::Error) -> bool {
    // the only way to tell it from an answer that took too long
    let ping_unanswered = || {
        let causes = iter::successors(error.source(), |&cause| cause.source());
        causes.into_iter().any(|cause| cause.to_string() == "keep-alive timed out")
    };
    error.is_request() && !error.is_connect() && (!error.is_timeout() || ping_unanswered())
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
        let root = format!("{origin}/");
        let _ = send(client(&root).head(&root).timeout(Duration::from_secs(5)));
    });
    if let Err(error) = spawned {
        log::warn!("could not start a thread to warm a connection: {error}");
    }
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
    use std::process::Command;

    use super::*;
    use crate::test_server::{Http2Server, Server};

    const TEXT: &str = "what was dictated";

    #[test]
    fn a_redirect_on_the_same_server_is_followed_with_the_text() {
        let server = Server::start(|request| match request {
            r if r.starts_with("POST /old ") => "307 Temporary Redirect\r\nLocation: /new".into(),
            _ => "200 OK".into(),
        });
        assert!(send(post(&format!("{}/old", server.url)).body(TEXT)).is_ok());
        let requests = server.requests();
        assert_eq!(requests.len(), 2);
        assert!(requests[1].starts_with("POST /new ") && requests[1].ends_with(TEXT));
    }

    #[test]
    fn a_redirect_to_another_server_is_an_error_and_sends_it_nothing() {
        for status in ["301 Moved Permanently", "302 Found", "307 Temporary Redirect", "308 Permanent Redirect"] {
            let other = Server::start(|_| "200 OK".into());
            let there = format!("{status}\r\nLocation: {}/v1", other.url);
            let server = Server::start(move |_| there.clone());
            assert_eq!(send(post(&server.url).body(TEXT)), Err(Failure::Redirected), "{status}");
            assert!(other.requests().is_empty(), "{status}");
        }
    }

    #[test]
    fn redirects_in_a_circle_end() {
        let server = Server::start(|_| "307 Temporary Redirect\r\nLocation: /".into());
        assert_eq!(send(post(&server.url).body(TEXT)), Err(Failure::Redirected));
        assert_eq!(server.requests().len(), MAX_REDIRECTS + 1);
    }

    #[test]
    fn a_proxy_does_not_get_what_stays_on_this_network() {
        const TARGET: &str = "DAO_TEST_TARGET";
        // The environment is read once, so a second run of this test makes the request.
        if let Ok(target) = std::env::var(TARGET) {
            assert!(send(post(&target).body(TEXT)).is_ok());
            return;
        }
        let server = Server::start(|_| "200 OK".into());
        let proxy = Server::start(|_| "200 OK".into());
        let ran = Command::new(std::env::current_exe().unwrap())
            .args(["--exact", "http::tests::a_proxy_does_not_get_what_stays_on_this_network"])
            .env(TARGET, &server.url)
            .env("HTTP_PROXY", &proxy.url)
            .env("http_proxy", &proxy.url)
            .env_remove("NO_PROXY")
            .env_remove("no_proxy")
            .output()
            .unwrap();
        assert!(ran.status.success());
        assert_eq!((proxy.requests().len(), server.requests().len()), (0, 1));
    }

    /// Short enough for a test, and speaking HTTP/2 without TLS.
    fn http2_client() -> Client {
        builder(Duration::from_millis(50), Duration::from_millis(200)).http2_prior_knowledge().build().unwrap()
    }

    #[test]
    fn an_idle_connection_is_kept_without_pings() {
        let server = Http2Server::start();
        let client = http2_client();
        assert!(send(client.get(&server.url)).is_ok());
        thread::sleep(Duration::from_millis(500));
        assert_eq!(server.pings(), 0);
        assert!(send(client.get(&server.url)).is_ok());
        assert_eq!(server.connections(), 1);
    }

    #[test]
    fn a_connection_that_died_while_idle_is_replaced_in_the_same_request() {
        let server = Http2Server::start();
        let client = http2_client();
        assert!(send(client.get(&server.url)).is_ok());
        server.silence_connections();
        thread::sleep(Duration::from_millis(100));
        let started = Instant::now();
        assert!(send(client.post(&server.url).body(TEXT).timeout(Duration::from_secs(10))).is_ok());
        assert_eq!(server.connections(), 2);
        assert!(started.elapsed() < Duration::from_secs(5), "found out by a ping, not by the request's limit");
    }

    #[test]
    fn an_answer_that_takes_too_long_is_not_asked_for_again() {
        let server = Server::start(|_| {
            thread::sleep(Duration::from_millis(400));
            "200 OK".into()
        });
        assert_eq!(send(get(&server.url).timeout(Duration::from_millis(100))), Err(Failure::TimedOut));
        thread::sleep(Duration::from_millis(500));
        assert_eq!(server.requests().len(), 1);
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
