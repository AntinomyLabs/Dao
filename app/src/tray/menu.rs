//! The lines of the menu. They stay the same objects and only their words change, since the menu
//! may be open while a dictation finishes; the submenus are filled anew when their lines change.

use std::sync::{Mutex, PoisonError};

use tauri::menu::{CheckMenuItem, IsMenuItem, Menu, MenuItem, PredefinedMenuItem, Submenu};
use tauri::{AppHandle, Result, Wry};

use super::view::{Action, Line, after_speaking, languages, microphones, recent};
use super::words::Words;
use crate::settings::Settings;
use crate::stores::HistoryItem;

pub struct TrayMenu {
    pub root: Menu<Wry>,
    copy_last: MenuItem<Wry>,
    recent: Submenu<Wry>,
    all_history: MenuItem<Wry>,
    dictate: MenuItem<Wry>,
    after: Choices,
    language: Choices,
    microphone: Choices,
    open: MenuItem<Wry>,
    settings: MenuItem<Wry>,
    quit: MenuItem<Wry>,
    /// What `recent` holds now.
    listed: Mutex<Vec<Line>>,
}

/// What the menu is drawn from.
pub struct Look<'a> {
    pub words: &'a Words,
    pub settings: &'a Settings,
    pub history: &'a [HistoryItem],
    pub has_last: bool,
    pub recording: bool,
    pub microphones: &'a [String],
}

impl TrayMenu {
    pub fn new(app: &AppHandle) -> Result<Self> {
        let item = |action: Action| MenuItem::with_id(app, action.id(), "", true, None::<&str>);
        let line = || PredefinedMenuItem::separator(app);
        let menu = Self {
            root: Menu::new(app)?,
            copy_last: item(Action::CopyLast)?,
            recent: Submenu::new(app, "", true)?,
            all_history: item(Action::AllHistory)?,
            dictate: item(Action::Dictate)?,
            after: Choices::new(app)?,
            language: Choices::new(app)?,
            microphone: Choices::new(app)?,
            open: item(Action::Open)?,
            settings: item(Action::Settings)?,
            quit: item(Action::Quit)?,
            listed: Mutex::default(),
        };
        menu.recent.append_items(&[&line()?, &menu.all_history])?;
        menu.root.append_items(&[
            &menu.copy_last,
            &menu.recent,
            &line()?,
            &menu.dictate,
            &menu.after.menu,
            &menu.language.menu,
            &menu.microphone.menu,
            &line()?,
            &menu.open,
            &menu.settings,
            &menu.quit,
        ])?;
        Ok(menu)
    }

    /// Call it on the main thread, where the menu cannot change in between.
    pub fn draw(&self, app: &AppHandle, look: &Look<'_>) -> Result<()> {
        let Look { words, settings, .. } = look;
        self.copy_last.set_text(&words.copy_last)?;
        self.copy_last.set_enabled(look.has_last)?;
        self.recent.set_text(&words.recent)?;
        self.all_history.set_text(&words.all_history)?;
        self.dictate.set_text(if look.recording { &words.finish } else { &words.start })?;
        self.open.set_text(&words.open)?;
        self.settings.set_text(&words.settings)?;
        self.quit.set_text(&words.quit)?;
        self.list_recent(app, recent(look.history))?;
        self.after.draw(app, &words.after, after_speaking(words), &Action::After(settings.after_recognition))?;
        self.language.draw(app, &words.language, languages(), &Action::Speak(settings.language))?;
        let microphones = microphones(look.microphones, settings, words);
        self.microphone.draw(app, &words.microphone, microphones, &Action::ListenTo(settings.input_device.clone()))
    }

    /// Before the line and "All history" at the end.
    fn list_recent(&self, app: &AppHandle, lines: Vec<Line>) -> Result<()> {
        let mut listed = self.listed.lock().unwrap_or_else(PoisonError::into_inner);
        if *listed == lines {
            return Ok(());
        }
        for _ in listed.drain(..) {
            self.recent.remove_at(0)?;
        }
        for (at, line) in lines.iter().enumerate() {
            self.recent.insert(&MenuItem::with_id(app, line.action.id(), &line.text, true, None::<&str>)?, at)?;
        }
        *listed = lines;
        Ok(())
    }
}

/// A submenu of which one line is ticked.
struct Choices {
    menu: Submenu<Wry>,
    items: Mutex<Vec<(Line, CheckMenuItem<Wry>)>>,
}

impl Choices {
    fn new(app: &AppHandle) -> Result<Self> {
        Ok(Self { menu: Submenu::new(app, "", true)?, items: Mutex::default() })
    }

    fn draw(&self, app: &AppHandle, title: &str, lines: Vec<Line>, chosen: &Action) -> Result<()> {
        self.menu.set_text(title)?;
        let mut items = self.items.lock().unwrap_or_else(PoisonError::into_inner);
        if !items.iter().map(|(line, _)| line).eq(&lines) {
            for _ in items.drain(..) {
                self.menu.remove_at(0)?;
            }
            for line in lines {
                let item = CheckMenuItem::with_id(app, line.action.id(), &line.text, true, false, None::<&str>)?;
                self.menu.append(&item as &dyn IsMenuItem<Wry>)?;
                items.push((line, item));
            }
        }
        // Always: a click ticks or unticks a line by itself, whatever comes of it.
        items.iter().try_for_each(|(line, item)| item.set_checked(line.action == *chosen))
    }
}
