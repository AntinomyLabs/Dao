//! Tiny servers on 127.0.0.1 for the tests: nothing here leaves the computer.

use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::thread;

/// Listens on a free port and gives each connection to `serve` on a thread of its own, with its
/// number. Returns the server's address.
fn listen(serve: impl Fn(TcpStream, usize) + Send + Sync + 'static) -> String {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let url = format!("http://{}", listener.local_addr().unwrap());
    let serve = Arc::new(serve);
    thread::spawn(move || {
        for (number, stream) in listener.incoming().flatten().enumerate() {
            let serve = Arc::clone(&serve);
            thread::spawn(move || serve(stream, number));
        }
    });
    url
}

/// Speaks HTTP/1.1, one request to a connection.
pub struct Server {
    pub url: String,
    requests: Arc<Mutex<Vec<String>>>,
}

impl Server {
    /// `answer`: from a whole request, the status and headers to answer, and the body after an
    /// empty line, if any.
    pub fn start(answer: impl Fn(&str) -> String + Send + Sync + 'static) -> Self {
        let requests = Arc::new(Mutex::new(Vec::new()));
        let kept = Arc::clone(&requests);
        let url = listen(move |mut stream, _| {
            let Some(request) = read_request(&mut stream) else { return };
            kept.lock().unwrap().push(request.clone());
            let answer = answer(&request);
            let (head, body) = answer.split_once("\r\n\r\n").unwrap_or((&answer, ""));
            let length = body.len();
            let _ = write!(stream, "HTTP/1.1 {head}\r\nContent-Length: {length}\r\nConnection: close\r\n\r\n{body}");
        });
        Self { url, requests }
    }

    /// The requests so far, each with its headers and body.
    pub fn requests(&self) -> Vec<String> {
        self.requests.lock().unwrap().clone()
    }
}

fn read_request(stream: &mut TcpStream) -> Option<String> {
    let mut bytes = Vec::new();
    loop {
        let mut chunk = [0; 4096];
        let read = stream.read(&mut chunk).ok().filter(|&read| read > 0)?;
        bytes.extend_from_slice(&chunk[..read]);
        let text = String::from_utf8_lossy(&bytes);
        let Some((head, body)) = text.split_once("\r\n\r\n") else { continue };
        let length = head
            .lines()
            .filter_map(|line| line.split_once(':'))
            .find(|(name, _)| name.eq_ignore_ascii_case("content-length"))
            .map_or(0, |(_, value)| value.trim().parse().unwrap_or(0));
        if body.len() >= length {
            return Some(text.into_owned());
        }
    }
}

/// Speaks as much HTTP/2 as it takes to answer "204 No Content" to everything.
pub struct Http2Server {
    pub url: String,
    pings: Arc<AtomicUsize>,
    connections: Arc<AtomicUsize>,
    /// Connections with a lower number than this get no answer to anything.
    silent_below: Arc<AtomicUsize>,
}

impl Http2Server {
    pub fn start() -> Self {
        let (pings, connections, silent_below) = <(Arc<AtomicUsize>, Arc<AtomicUsize>, Arc<AtomicUsize>)>::default();
        let (pinged, connected, silenced) = (Arc::clone(&pings), Arc::clone(&connections), Arc::clone(&silent_below));
        let url = listen(move |stream, number| {
            connected.fetch_add(1, Ordering::SeqCst);
            speak_http2(stream, &pinged, || number < silenced.load(Ordering::SeqCst));
        });
        Self { url, pings, connections, silent_below }
    }

    /// The connections made so far stay open and say nothing more, as after a change of network.
    pub fn silence_connections(&self) {
        self.silent_below.store(self.connections(), Ordering::SeqCst);
    }

    pub fn pings(&self) -> usize {
        self.pings.load(Ordering::SeqCst)
    }

    pub fn connections(&self) -> usize {
        self.connections.load(Ordering::SeqCst)
    }
}

/// Until the client hangs up. A frame is its length (3 bytes), type, flags and stream (4 bytes),
/// then the payload.
fn speak_http2(mut stream: TcpStream, pings: &AtomicUsize, silent: impl Fn() -> bool) -> Option<()> {
    const HEADERS: u8 = 1;
    const DATA: u8 = 0;
    const SETTINGS: u8 = 4;
    const PING: u8 = 6;
    const ACK: u8 = 1;
    const END_STREAM: u8 = 1;
    const END_HEADERS: u8 = 4;
    /// ":status: 204" in HPACK's table.
    const NO_CONTENT: u8 = 0x89;

    let frame = |kind: u8, flags: u8, id: [u8; 4], payload: &[u8]| {
        let mut bytes = vec![0, 0, payload.len() as u8, kind, flags];
        bytes.extend(id);
        bytes.extend(payload);
        bytes
    };
    let mut preface = [0; 24];
    stream.read_exact(&mut preface).ok()?;
    stream.write_all(&frame(SETTINGS, 0, [0; 4], &[])).ok()?;
    loop {
        let mut head = [0; 9];
        stream.read_exact(&mut head).ok()?;
        let [a, b, c, kind, flags, id @ ..] = head;
        let mut payload = vec![0; u32::from_be_bytes([0, a, b, c]) as usize];
        stream.read_exact(&mut payload).ok()?;
        let answer = match kind {
            SETTINGS if flags & ACK == 0 => frame(SETTINGS, ACK, [0; 4], &[]),
            PING if flags & ACK == 0 => {
                pings.fetch_add(1, Ordering::SeqCst);
                frame(PING, ACK, [0; 4], &payload)
            }
            HEADERS | DATA if flags & END_STREAM != 0 => frame(HEADERS, END_STREAM | END_HEADERS, id, &[NO_CONTENT]),
            _ => continue,
        };
        if !silent() {
            stream.write_all(&answer).ok()?;
        }
    }
}
