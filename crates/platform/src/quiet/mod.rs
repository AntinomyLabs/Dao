//! Muting the computer while the user speaks: music and videos do not distract, and the
//! microphone does not hear them.
//!
//! What plays goes on silently, whichever app plays it. An output the user muted stays as it is.
//!
//! The system stays muted when the app crashes or is killed meanwhile, so which output it is
//! waits in a small file for the next start.
//!
//! A system's module says which output is in use (`audible_output`) and mutes it, gives the name
//! under which it will be known in a later run (`name`), and finds one by it if it is still muted
//! (`muted_output`).

#[cfg(target_os = "linux")]
mod linux;
#[cfg(target_os = "macos")]
mod macos;
mod note;
#[cfg(target_os = "windows")]
mod windows;

use std::path::Path;
use std::sync::{Mutex, MutexGuard, OnceLock, PoisonError};

#[cfg(target_os = "linux")]
use linux as sys;
#[cfg(target_os = "macos")]
use macos as sys;
#[cfg(target_os = "windows")]
use windows as sys;

use note::Note;

/// The output that is muted now, and by this app: only that one gets its sound back.
static MUTED: Mutex<Option<sys::Output>> = Mutex::new(None);
/// Set at the start of the app; without it nothing is noted.
static NOTE: OnceLock<Note> = OnceLock::new();

/// The computer is muted until this is dropped.
#[must_use]
pub struct Quiet(());

impl Drop for Quiet {
    fn drop(&mut self) {
        end();
    }
}

/// Gives the sound back that a crash or a forced quit has left off, and from now on notes in
/// `dir` what is muted. To be called once, at the start of the app, before any [`begin`].
///
/// Only the very output that was noted, and only if it is still muted: one the user turned on
/// since, or muted before 道 did, stays as it is.
pub fn undo_leftover(dir: &Path) {
    let note = NOTE.get_or_init(|| Note::in_dir(dir));
    undo(note, sys::muted_output, |output| {
        let is_back = sys::set_muted(&output, false);
        log::info!("the sound was left off by an earlier run; turned on again: {is_back}");
    });
}

/// `still_muted` finds the output of a name if it is there and muted.
fn undo<O>(note: &Note, still_muted: impl FnOnce(&str) -> Option<O>, unmute: impl FnOnce(O)) {
    if let Some(output) = note.take().and_then(|name| still_muted(&name)) {
        unmute(output);
    }
}

/// Mutes the output in use. One that cannot be muted, as some monitors, plays on.
pub fn begin() -> Quiet {
    let mut muted = muted();
    if muted.is_none() {
        *muted = sys::audible_output().filter(|output| sys::set_muted(output, true));
        if let (Some(note), Some(name)) = (NOTE.get(), muted.as_ref().and_then(sys::name)) {
            note.write(&name);
        }
    }
    Quiet(())
}

/// Gives the sound back now, whoever still holds a [`Quiet`]: for when the app quits.
pub fn end() {
    let mut muted = muted(); // held to the end, so the note is not that of a new begin
    let Some(output) = muted.take() else { return };
    if !sys::set_muted(&output, false) {
        // Unplugged, most likely. The note stays: if it is still muted at the next start, that is us.
        return log::warn!("the sound could not be turned on again");
    }
    if let Some(note) = NOTE.get() {
        note.take();
    }
}

fn muted() -> MutexGuard<'static, Option<sys::Output>> {
    MUTED.lock().unwrap_or_else(PoisonError::into_inner)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_what_was_noted_and_is_still_muted_gets_its_sound_back_and_only_once() {
        let dir = std::env::temp_dir().join(format!("dao-quiet-undo-{}", std::process::id()));
        let note = Note::in_dir(&dir);
        // the name of the output that got its sound back
        let undone = |is_muted: bool| {
            let mut undone = None;
            undo(&note, |name| is_muted.then(|| name.to_owned()), |output| undone = Some(output));
            undone
        };
        assert_eq!(undone(true), None, "nothing was noted, so the user muted it");
        note.write("speakers");
        assert_eq!(undone(true).as_deref(), Some("speakers"));
        assert_eq!(undone(true), None, "muted by the user since");
        note.write("speakers");
        assert_eq!(undone(false), None, "the user has turned it on");
        assert_eq!(undone(true), None, "and muted it again");
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
