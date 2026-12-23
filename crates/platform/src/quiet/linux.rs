//! `pactl`, which comes with PulseAudio and works with PipeWire as well. Without it nothing is muted.

use std::process::Command;

/// A sink's name.
pub(super) type Output = String;

/// The output in use, unless it is muted already.
pub(super) fn audible_output() -> Option<Output> {
    let sink = pactl(&["get-default-sink"])?;
    (pactl(&["get-sink-mute", &sink])? == "Mute: no").then_some(sink)
}

/// The same in every run.
pub(super) fn name(sink: &Output) -> Option<String> {
    Some(sink.clone())
}

/// The sink of this name, if it is muted.
pub(super) fn muted_output(name: &str) -> Option<Output> {
    (pactl(&["get-sink-mute", name])? == "Mute: yes").then(|| name.to_owned())
}

pub(super) fn set_muted(sink: &Output, muted: bool) -> bool {
    pactl(&["set-sink-mute", sink, if muted { "1" } else { "0" }]).is_some()
}

/// What it prints, in English. `None` when it fails.
fn pactl(arguments: &[&str]) -> Option<String> {
    let output = Command::new("pactl").args(arguments).env("LC_ALL", "C").output().ok()?;
    output.status.success().then(|| String::from_utf8_lossy(&output.stdout).trim().to_owned())
}
