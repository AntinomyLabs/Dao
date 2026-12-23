//! The clipboard through `arboard` (Wayland data-control where the compositor offers it, else
//! X11). Only text is saved and restored: Linux offers no general way to copy every format.
//! On Linux the app that copied must keep serving the clipboard, so one `Clipboard` lives for
//! the whole run.

use std::sync::mpsc::{self, Sender};
use std::sync::{Mutex, PoisonError};
use std::thread;
use std::time::Duration;

use arboard::{Clipboard, GetExtLinux, LinuxClipboardKind, SetExtLinux};

use crate::insert::Purpose;

/// An app gets this long to hand over what was copied in it.
const PATIENCE: Duration = Duration::from_secs(1);

/// The text the clipboard held.
pub(in crate::insert) struct SavedClipboard {
    text: String,
}

/// The text we put on the clipboard. Linux has no change counter, so "still ours" means
/// "still this text".
pub(in crate::insert) struct Mark {
    text: String,
}

type Job = Box<dyn FnOnce(&mut Clipboard) + Send>;

/// Runs `f` on the thread that has the clipboard; `None` when there is none, or no answer. An app
/// that hangs when asked for what was copied in it would otherwise hold up this dictation and all
/// after it: the thread is then left waiting, and the next use gets a new one.
fn with_clipboard<R: Send + 'static>(f: impl FnOnce(&mut Clipboard) -> R + Send + 'static) -> Option<R> {
    static JOBS: Mutex<Option<Sender<Job>>> = Mutex::new(None);
    let mut jobs = JOBS.lock().unwrap_or_else(PoisonError::into_inner);
    if jobs.is_none() {
        *jobs = Some(start());
    }
    let (answer, answered) = mpsc::channel();
    let job: Job = Box::new(move |clipboard| drop(answer.send(f(clipboard))));
    jobs.as_ref()?.send(job).ok();
    let result = answered.recv_timeout(PATIENCE);
    if let Err(error) = &result {
        log::warn!("clipboard: no answer: {error}");
        *jobs = None;
    }
    result.ok()
}

fn start() -> Sender<Job> {
    let (jobs, queue) = mpsc::channel::<Job>();
    let work = move || match Clipboard::new() {
        Ok(mut clipboard) => queue.into_iter().for_each(|job| job(&mut clipboard)),
        Err(error) => log::warn!("clipboard unavailable: {error}"),
    };
    if let Err(error) = thread::Builder::new().name("dao-clipboard".into()).spawn(work) {
        log::warn!("clipboard unavailable: {error}");
    }
    jobs
}

/// `None` when it held nothing, or something else than text.
pub(in crate::insert) fn save_clipboard() -> Option<SavedClipboard> {
    with_clipboard(|clipboard| clipboard.get_text().ok()).flatten().map(|text| SavedClipboard { text })
}

impl SavedClipboard {
    /// It still holds this.
    pub(in crate::insert) fn is_current(&self) -> bool {
        holds(&Mark { text: self.text.clone() })
    }

    /// Clipboard histories have listed it already, unless it came from a password manager.
    pub(in crate::insert) fn restore(self) {
        with_clipboard(|clipboard| clipboard.set().exclude_from_history().text(self.text));
    }
}

pub(in crate::insert) fn put_text(text: &str, purpose: Purpose) -> Result<Mark, String> {
    let copy = text.to_owned();
    with_clipboard(move |clipboard| match purpose {
        Purpose::Paste => clipboard.set().exclude_from_history().text(copy),
        Purpose::Keep => clipboard.set_text(copy),
    })
    .ok_or("no clipboard")?
    .map_err(|e| format!("the clipboard refused the text: {e}"))?;
    Ok(Mark { text: text.to_owned() })
}

/// What was copied also counts as selected, for the apps that paste that.
pub(super) fn select_too() {
    let done = with_clipboard(|clipboard| {
        let text = clipboard.get().clipboard(LinuxClipboardKind::Clipboard).text()?;
        clipboard.set().clipboard(LinuxClipboardKind::Primary).exclude_from_history().text(text)
    });
    if let Some(Err(error)) = done {
        log::warn!("clipboard: a terminal may not paste: {error}");
    }
}

pub(in crate::insert) fn holds(mark: &Mark) -> bool {
    let text = mark.text.clone();
    with_clipboard(move |clipboard| clipboard.get_text().is_ok_and(|held| held == text)).unwrap_or(false)
}
