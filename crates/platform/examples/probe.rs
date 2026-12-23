//! Tries each part of the crate on this computer and prints what it found: permissions, the
//! focused app and field, the front window, the spelling dictionary, and (with `--hotkey`)
//! taps of the two default hotkeys for ten seconds. Text from other apps is never printed, only
//! counts. With `--mute` it only mutes the computer for half a second.
//!
//! `cargo run -p platform --example probe -- [--hotkey | --mute]`, then switch to another app within
//! three seconds.

use std::time::{Duration, Instant};

use platform::{focus, hotkey, permissions, quiet, spelling};

fn main() {
    if std::env::args().any(|argument| argument == "--mute") {
        let started = Instant::now();
        let quiet = quiet::begin();
        println!("muted in {:?}", started.elapsed());
        std::thread::sleep(Duration::from_millis(500));
        let started = Instant::now();
        drop(quiet);
        println!("the sound is back in {:?}", started.elapsed());
        return;
    }
    for kind in permissions::PermissionKind::ALL {
        println!("permission {kind:?}: {:?}", permissions::check(kind));
    }
    println!("spelling: hello={} helo={}", spelling::is_known_word("hello"), spelling::is_known_word("helo"));

    println!("switch to another app now…");
    std::thread::sleep(Duration::from_secs(3));
    let started = Instant::now();
    let Some(target) = focus::focused_target() else {
        println!("no focused app");
        return;
    };
    println!("focused: {target:?} named={} in {:?}", target.app_name.is_some(), started.elapsed());

    let snapshot = focus::snapshot(&target);
    println!(
        "field: secure={} selected_chars={:?} visible_chars={:?} editable_now={}",
        snapshot.is_secure,
        snapshot.selected.map(|text| text.chars().count()),
        snapshot.visible.map(|text| text.chars().count()),
        focus::is_editable(&target),
    );
    let around = focus::text_around_cursor(&target, focus::CURSOR_CONTEXT);
    println!("around cursor: {:?}", around.map(|(before, after)| (before.chars().count(), after.chars().count())));

    let started = Instant::now();
    let window = focus::read_window(&target, &|| started.elapsed() < Duration::from_secs(10));
    let chars: usize = window.texts.iter().map(|text| text.chars().count()).sum();
    println!(
        "window: title={} texts={} chars={} visited={} stopped_early={} in {:?}",
        window.title.is_some(),
        window.texts.len(),
        chars,
        window.visited,
        window.stopped_early,
        started.elapsed(),
    );

    if std::env::args().any(|arg| arg == "--hotkey") {
        match hotkey::listen(&[hotkey::Hotkey::default(), hotkey::Hotkey::REWRITE], |event| {
            println!("hotkey: {event:?}")
        }) {
            Ok(listener) => {
                println!("tap the dictation or the rewrite key within ten seconds…");
                std::thread::sleep(Duration::from_secs(10));
                drop(listener);
            }
            Err(e) => println!("hotkey: {e}"),
        }
    }
}
