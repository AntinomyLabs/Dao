//! The tray icon (the menu bar on a Mac) and its menu, in the interface language: what is wanted
//! between two dictations without opening the window. The icon shows when 道 is listening.
//!
//! - `words`: the menu's words, which the page sends.
//! - `view`: what the menu says and what its lines do, apart from the menu itself.
//! - `menu`: the lines.

mod menu;
mod view;
mod words;

use std::sync::{Mutex, MutexGuard, PoisonError};
use std::thread;

use serde_json::json;
#[cfg(target_os = "macos")]
use tauri::image::Image;
use tauri::tray::{TrayIcon, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Manager};

use crate::settings::AfterRecognition;
use crate::state::AppState;
use crate::stores::HistoryItem;
use crate::{commands, windows};
use menu::{Look, TrayMenu};
use view::{Action, Said};
pub use words::Words;

struct Tray {
    icon: TrayIcon,
    menu: TrayMenu,
    state: Mutex<State>,
}

#[derive(Default)]
struct State {
    words: Words,
    recording: bool,
    /// Said since 道 started. Before that, the newest in History counts.
    last: Option<Said>,
    microphones: Vec<String>,
}

impl Tray {
    fn state(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

pub fn setup(app: &AppHandle) -> tauri::Result<()> {
    let menu = TrayMenu::new(app)?;
    let icon = TrayIconBuilder::with_id("dao")
        .menu(&menu.root)
        .on_menu_event(|app, event| {
            if let Some(action) = Action::of(event.id.as_ref()) {
                act(app, action);
            }
        })
        // The pointer is about to open the menu: a microphone may have come or gone since the last
        // time. Linux does not tell.
        .on_tray_icon_event(|icon, event| {
            if matches!(event, TrayIconEvent::Enter { .. }) {
                read_microphones(icon.app_handle());
            }
        });
    #[cfg(not(target_os = "macos"))]
    let icon = match app.default_window_icon() {
        Some(image) => icon.icon(image.clone()),
        None => icon,
    };
    app.manage(Tray { icon: icon.build(app)?, menu, state: Mutex::default() });
    draw(app);
    read_microphones(app);
    Ok(())
}

pub fn set_words(app: &AppHandle, words: Words) {
    update(app, |state| state.words = words);
}

pub fn show_recording(app: &AppHandle, recording: bool) {
    update(app, |state| state.recording = recording);
}

/// A dictation is done, or was recognized after all.
pub fn said(app: &AppHandle, item: &HistoryItem) {
    update(app, |state| {
        if let Some(said) = Said::of(item) {
            state.last = Some(said);
        }
    });
}

/// The user deleted a dictation, or with `None` all of them.
pub fn forget(app: &AppHandle, id: Option<&str>) {
    update(app, |state| {
        if id.is_none_or(|id| state.last.as_ref().is_some_and(|last| last.id == id)) {
            state.last = None;
        }
    });
}

fn update(app: &AppHandle, change: impl FnOnce(&mut State)) {
    let Some(tray) = app.try_state::<Tray>() else { return };
    change(&mut tray.state());
    draw(app);
}

/// Shows how things are now. Whoever calls it does not wait: a dictation is not held up by a menu.
pub fn draw(app: &AppHandle) {
    let handle = app.clone();
    let drawn = app.run_on_main_thread(move || {
        if let Err(error) = draw_now(&handle) {
            log::warn!("the tray could not be updated: {error}");
        }
    });
    if let Err(error) = drawn {
        log::warn!("the tray could not be updated: {error}");
    }
}

fn draw_now(app: &AppHandle) -> tauri::Result<()> {
    let Some(tray) = app.try_state::<Tray>() else { return Ok(()) };
    let kept = app.state::<AppState>();
    let settings = kept.settings();
    let state = tray.state();
    let State { words, recording, microphones, .. } = &*state;
    {
        let history = kept.history();
        let has_last = state.last.is_some() || history.items().iter().any(|item| Said::of(item).is_some());
        let look =
            Look { words, settings: &settings, history: history.items(), has_last, recording: *recording, microphones };
        tray.menu.draw(app, &look)?;
    }
    tray.icon.set_tooltip(Some(if *recording { &words.listening } else { "道" }))?;
    #[cfg(target_os = "macos")]
    tray.icon.set_icon_templated(Some(menu_bar_mark(*recording)?))?;
    Ok(())
}

/// On a thread of its own: asking the system for them takes a moment.
fn read_microphones(app: &AppHandle) {
    let app = app.clone();
    thread::spawn(move || {
        let found = speech::input_devices();
        let Some(tray) = app.try_state::<Tray>() else { return };
        if tray.state().microphones != found {
            update(&app, |state| state.microphones = found);
        }
    });
}

fn act(app: &AppHandle, action: Action) {
    let state = app.state::<AppState>();
    match action {
        Action::CopyLast => copy(app, last_said(app)),
        Action::Copy(id) => copy(app, state.history().get(&id).map(|item| item.text.clone())),
        Action::AllHistory => windows::show_main_on(app, "history"),
        Action::Dictate => state.dictations.toggle(),
        Action::After(after) => {
            let settings = state.settings();
            if after != AfterRecognition::AsSpoken && settings.check_notice(settings.llm_is_online()).is_err() {
                // The note on online services comes first, and the window shows it there.
                windows::show_main_on(app, "settings/dictate");
                draw(app);
            } else {
                save(app, json!({ "afterRecognition": after }));
            }
        }
        Action::Speak(language) => save(app, json!({ "language": language })),
        Action::ListenTo(name) => save(app, json!({ "inputDevice": name })),
        Action::Open => windows::show_main(app),
        Action::Settings => windows::show_main_on(app, "settings"),
        Action::Quit => app.exit(0),
    }
}

fn last_said(app: &AppHandle) -> Option<String> {
    let last = app.state::<Tray>().state().last.as_ref().map(|said| said.text.clone());
    last.or_else(|| app.state::<AppState>().history().items().iter().find_map(Said::of).map(|said| said.text))
}

/// On a thread of its own: another use of the clipboard may have to end first.
fn copy(app: &AppHandle, text: Option<String>) {
    let Some(text) = text else { return };
    let app = app.clone();
    thread::spawn(move || {
        let copied = platform::insert::copy_text(&text);
        match &copied {
            Ok(()) => log::info!("copied from the menu: {} characters", text.chars().count()),
            Err(error) => log::warn!("not copied from the menu: {error}"),
        }
        app.state::<AppState>().dictations.say_copied(copied);
    });
}

fn save(app: &AppHandle, patch: serde_json::Value) {
    let app = app.clone();
    thread::spawn(move || {
        if let Err(error) = commands::change_settings(&app, &patch) {
            log::warn!("settings not saved: {error}");
            crate::events::error(&app, None, &error);
            draw(&app);
        }
    });
}

/// The mark in black on clear, which the system tints for light and dark menu bars; with a dot
/// beside it while recording.
#[cfg(target_os = "macos")]
fn menu_bar_mark(recording: bool) -> tauri::Result<Image<'static>> {
    Image::from_bytes(if recording {
        include_bytes!("../../icons/tray-recording-template.png")
    } else {
        include_bytes!("../../icons/tray-template.png")
    })
}
