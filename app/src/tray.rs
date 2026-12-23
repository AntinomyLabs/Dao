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

/// The interface language (`UiLang` in ui/shared/lang.ts). The capsule's page tells it, being the
/// one that is always there.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Language {
    #[default]
    En,
    Zh,
}

struct Words {
    open: &'static str,
    start: &'static str,
    finish: &'static str,
    quit: &'static str,
    listening: &'static str,
}

const EN: Words = Words {
    open: "Open 道",
    start: "Start dictating",
    finish: "Stop and write it down",
    quit: "Quit 道",
    listening: "道 · Listening",
};
const ZH: Words =
    Words {
        open: "打开道", start: "开始听写", finish: "结束并输入", quit: "退出道", listening: "道 · 正在听"
    };

struct Tray {
    icon: TrayIcon,
    open: MenuItem<Wry>,
    dictate: MenuItem<Wry>,
    quit: MenuItem<Wry>,
    state: Mutex<State>,
}

#[derive(Clone, Copy, Default)]
struct State {
    language: Language,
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

pub fn set_language(app: &AppHandle, language: Language) {
    update(app, |state| state.language = language);
}

pub fn show_recording(app: &AppHandle, recording: bool) {
    update(app, |state| state.recording = recording);
}

fn update(app: &AppHandle, change: impl FnOnce(&mut State)) {
    let Some(tray) = app.try_state::<Tray>() else { return };
    let state = {
        let mut state = tray.state.lock().unwrap_or_else(PoisonError::into_inner);
        change(&mut state);
        *state
    };
    if let Err(error) = tray.draw(state) {
        log::warn!("the tray could not be updated: {error}");
    }
}

impl Tray {
    fn draw(&self, State { language, recording }: State) -> tauri::Result<()> {
        let words = match language {
            Language::En => &EN,
            Language::Zh => &ZH,
        };
        self.open.set_text(words.open)?;
        self.dictate.set_text(if recording { words.finish } else { words.start })?;
        self.quit.set_text(words.quit)?;
        self.icon.set_tooltip(Some(if recording { words.listening } else { "道" }))?;
        #[cfg(target_os = "macos")]
        self.icon.set_icon_templated(Some(menu_bar_mark(recording)?))?;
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
