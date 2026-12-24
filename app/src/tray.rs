//! The tray icon (the menu bar on a Mac) and its menu, in the interface language. The icon and
//! the menu show when 道 is listening.

use std::sync::{Mutex, PoisonError};

use serde::Deserialize;
#[cfg(target_os = "macos")]
use tauri::image::Image;
use tauri::menu::{Menu, MenuItem, PredefinedMenuItem};
use tauri::tray::{TrayIcon, TrayIconBuilder};
use tauri::{AppHandle, Manager, Wry};

use crate::state::AppState;
use crate::windows;

/// The words of the menu, in the interface language (`tray` in ui/shared/messages). The capsule's
/// page sends them, being the one that is always there, so the languages are kept in one place.
#[derive(Clone, Deserialize)]
pub struct Words {
    open: String,
    start: String,
    finish: String,
    quit: String,
    listening: String,
}

/// Until the page has loaded, or if it never does.
impl Default for Words {
    fn default() -> Self {
        Self {
            open: "Open 道".into(),
            start: "Start dictating".into(),
            finish: "Stop and write it down".into(),
            quit: "Quit 道".into(),
            listening: "道 · Listening".into(),
        }
    }
}

struct Tray {
    icon: TrayIcon,
    open: MenuItem<Wry>,
    dictate: MenuItem<Wry>,
    quit: MenuItem<Wry>,
    state: Mutex<State>,
}

#[derive(Clone, Default)]
struct State {
    words: Words,
    recording: bool,
}

pub fn setup(app: &AppHandle) -> tauri::Result<()> {
    let item = |id| MenuItem::with_id(app, id, "", true, None::<&str>);
    let (open, dictate, quit) = (item("open")?, item("dictate")?, item("quit")?);
    let menu = Menu::with_items(app, &[&open, &dictate, &PredefinedMenuItem::separator(app)?, &quit])?;
    let icon = TrayIconBuilder::with_id("dao").menu(&menu).on_menu_event(|app, event| match event.id.as_ref() {
        "open" => windows::show_main(app),
        "dictate" => app.state::<AppState>().dictations.toggle(),
        "quit" => app.exit(0),
        _ => {}
    });
    #[cfg(not(target_os = "macos"))]
    let icon = match app.default_window_icon() {
        Some(image) => icon.icon(image.clone()),
        None => icon,
    };
    app.manage(Tray { icon: icon.build(app)?, open, dictate, quit, state: Mutex::default() });
    update(app, |_| {});
    Ok(())
}

pub fn set_words(app: &AppHandle, words: Words) {
    update(app, |state| state.words = words);
}

pub fn show_recording(app: &AppHandle, recording: bool) {
    update(app, |state| state.recording = recording);
}

fn update(app: &AppHandle, change: impl FnOnce(&mut State)) {
    let Some(tray) = app.try_state::<Tray>() else { return };
    let state = {
        let mut state = tray.state.lock().unwrap_or_else(PoisonError::into_inner);
        change(&mut state);
        state.clone()
    };
    if let Err(error) = tray.draw(&state) {
        log::warn!("the tray could not be updated: {error}");
    }
}

impl Tray {
    fn draw(&self, State { words, recording }: &State) -> tauri::Result<()> {
        self.open.set_text(&words.open)?;
        self.dictate.set_text(if *recording { &words.finish } else { &words.start })?;
        self.quit.set_text(&words.quit)?;
        self.icon.set_tooltip(Some(if *recording { &words.listening } else { "道" }))?;
        #[cfg(target_os = "macos")]
        self.icon.set_icon_templated(Some(menu_bar_mark(*recording)?))?;
        Ok(())
    }
}

/// The mark in black on clear, which the system tints for light and dark menu bars; with a dot
/// beside it while recording.
#[cfg(target_os = "macos")]
fn menu_bar_mark(recording: bool) -> tauri::Result<Image<'static>> {
    Image::from_bytes(if recording {
        include_bytes!("../icons/tray-recording-template.png")
    } else {
        include_bytes!("../icons/tray-template.png")
    })
}
