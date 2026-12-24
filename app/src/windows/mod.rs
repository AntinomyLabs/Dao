//! The two windows, as tauri.conf.json describes them. The capsule is created at launch and only
//! ever shown and hidden, so it appears instantly. The main window exists only while it is open:
//! its page takes about 100 MB, which 道 does not hold all day in the menu bar.

mod clicks;

use std::thread;

use tauri::{
    AppHandle, LogicalPosition, Manager, Monitor, PhysicalPosition, Position, WebviewUrl, WebviewWindow,
    WebviewWindowBuilder,
};

pub use clicks::set_pill;

use crate::events;
use crate::state::AppState;

const MAIN: &str = "main";
const CAPSULE: &str = "capsule";
/// Gap between the capsule's window and the bottom of the screen (above the Dock), in logical
/// pixels. The pill sits 11 more above it, in the window's see-through margin.
const CAPSULE_BOTTOM_GAP: f64 = 28.0;
/// As in tauri.conf.json.
const CAPSULE_SIZE: (f64, f64) = (380.0, 56.0);

/// The capsule stays above other windows, at the bottom centre and without taking the focus, none of
/// which Wayland lets an app ask for. Its X11 side does (XWayland). Without that, or where the user
/// chose with `GDK_BACKEND`, it is as before. Call it before the first window.
#[cfg(target_os = "linux")]
pub fn prefer_x11() {
    gtk::gdk::set_allowed_backends("x11,*");
}

pub fn setup(app: &AppHandle) {
    make_capsule_a_panel(app);
}

/// Opens the main window, or brings it to the front. Closing it leaves the app in the tray, since
/// the capsule's window is still there.
pub fn show_main(app: &AppHandle) {
    open_main(app, None);
}

/// The same, on one of its pages: "history", or with a tab "settings/dictate".
pub fn show_main_on(app: &AppHandle, place: &'static str) {
    open_main(app, Some(place));
}

fn open_main(app: &AppHandle, place: Option<&'static str>) {
    if let Some(main) = app.get_webview_window(MAIN) {
        if let Some(place) = place {
            events::open_page(app, place);
        }
        return bring_forward(&main);
    }
    // On a thread of its own: Windows locks up when a window is made while an event is handled.
    let app = app.clone();
    thread::spawn(move || match create_main(&app, place) {
        Ok(main) => bring_forward(&main),
        // asked for twice, and the other one was quicker
        Err(tauri::Error::WebviewLabelAlreadyExists(_) | tauri::Error::WindowLabelAlreadyExists(_)) => {}
        Err(error) => log::error!("the main window could not be opened: {error}"),
    });
}

fn bring_forward(main: &WebviewWindow) {
    let _ = main.show();
    let _ = main.unminimize();
    let _ = main.set_focus();
}

fn create_main(app: &AppHandle, place: Option<&str>) -> tauri::Result<WebviewWindow> {
    let config = app.config().app.windows.iter().find(|window| window.label == MAIN);
    let mut config = config.ok_or(tauri::Error::WindowNotFound)?.clone();
    if let Some(place) = place {
        // read by ui/main/state/navigation.ts
        config.url = WebviewUrl::App(format!("index.html#{place}").into());
    }
    // the last one may have been closed in the middle of the walkthrough
    app.state::<AppState>().set_practice(None);
    WebviewWindowBuilder::from_config(app, &config)?.build()
}

/// Shows the capsule at the bottom centre of the screen the pointer is on, without taking
/// focus from the app being dictated into. Safe to call from any thread.
pub fn show_capsule(app: &AppHandle) {
    let Some(capsule) = app.get_webview_window(CAPSULE) else {
        return;
    };
    let place = capsule_place(app, &capsule);
    #[cfg(not(target_os = "linux"))]
    if let Some(place) = place {
        clicks::follow(app, place);
    }
    on_main_thread(app, move |app| {
        if let Some(place) = place {
            let _ = capsule.set_position(place.position());
        }
        #[cfg(target_os = "macos")]
        {
            use tauri_nspanel::ManagerExt;
            if let Ok(panel) = app.get_webview_panel(CAPSULE) {
                panel.order_front_regardless();
                return;
            }
        }
        #[cfg(not(target_os = "macos"))]
        let _ = app;
        let _ = capsule.show();
    });
}

/// Safe to call from any thread.
pub fn hide_capsule(app: &AppHandle) {
    #[cfg(not(target_os = "linux"))]
    clicks::stop();
    on_main_thread(app, |app| {
        #[cfg(target_os = "macos")]
        {
            use tauri_nspanel::ManagerExt;
            if let Ok(panel) = app.get_webview_panel(CAPSULE) {
                panel.hide();
                return;
            }
        }
        if let Some(capsule) = app.get_webview_window(CAPSULE) {
            let _ = capsule.hide();
        }
    });
}

/// The capsule panel is driven through AppKit directly, which takes window calls only on the
/// main thread: WebKit ends the app when one comes from elsewhere, and dictation runs on its
/// own threads. Calls keep their order, so a show followed by a hide ends hidden.
fn on_main_thread(app: &AppHandle, work: impl FnOnce(&AppHandle) + Send + 'static) {
    let handle = app.clone();
    if let Err(error) = app.run_on_main_thread(move || work(&handle)) {
        log::warn!("the capsule could not be updated: {error}");
    }
}

/// Where the capsule's window goes, in the units its system places windows in.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Place {
    corner: (f64, f64),
    /// Such units to a logical pixel.
    scale: f64,
    /// The pointer's pixels to such a unit.
    pointer: f64,
}

impl Place {
    fn position(&self) -> Position {
        if cfg!(target_os = "macos") {
            LogicalPosition::new(self.corner.0, self.corner.1).into()
        } else {
            PhysicalPosition::new(self.corner.0, self.corner.1).into()
        }
    }

    /// How far the pointer is from the window's corner, in logical pixels.
    #[cfg_attr(target_os = "linux", allow(dead_code))]
    fn in_capsule(&self, pointer: (f64, f64)) -> (f64, f64) {
        let from = |pointer: f64, corner: f64| (pointer / self.pointer - corner) / self.scale;
        (from(pointer.0, self.corner.0), from(pointer.1, self.corner.1))
    }
}

fn capsule_place(app: &AppHandle, capsule: &WebviewWindow) -> Option<Place> {
    let pointer = app.cursor_position().ok()?;
    let primary = capsule.primary_monitor().ok().flatten();
    // macOS and Linux look a monitor up in points, but give the pointer in pixels of the primary one.
    let unit = if cfg!(windows) { 1.0 } else { primary.as_ref().map_or(1.0, Monitor::scale_factor) };
    let monitor = app.monitor_from_point(pointer.x / unit, pointer.y / unit).ok().flatten().or(primary)?;
    let area = monitor.work_area();
    let scale = monitor.scale_factor();
    if cfg!(target_os = "macos") {
        // In points, which mean the same on every screen: pixels would be read at the scale of
        // the screen the capsule was on last.
        let (corner, size) = (area.position.to_logical::<f64>(scale), area.size.to_logical::<f64>(scale));
        let corner = bottom_centre((corner.x, corner.y), (size.width, size.height), 1.0);
        return Some(Place { corner, scale: 1.0, pointer: unit });
    }
    let corner = (f64::from(area.position.x), f64::from(area.position.y));
    let corner = bottom_centre(corner, (f64::from(area.size.width), f64::from(area.size.height)), scale);
    Some(Place { corner, scale, pointer: 1.0 })
}

/// The capsule's top left corner in a screen's free area, with `scale` units to a logical pixel.
fn bottom_centre(corner: (f64, f64), area: (f64, f64), scale: f64) -> (f64, f64) {
    let (width, height) = (CAPSULE_SIZE.0 * scale, CAPSULE_SIZE.1 * scale);
    (corner.0 + (area.0 - width) / 2.0, corner.1 + area.1 - height - CAPSULE_BOTTOM_GAP * scale)
}

#[cfg(target_os = "macos")]
tauri_nspanel::tauri_panel! {
    panel!(CapsulePanel {
        config: {
            can_become_key_window: false,
            is_floating_panel: true
        }
    })
}

/// On macOS a non-activating panel is the only kind of window that can be clicked (✓ / ✕)
/// without taking focus from the app being dictated into.
fn make_capsule_a_panel(app: &AppHandle) {
    #[cfg(target_os = "macos")]
    {
        use tauri_nspanel::{CollectionBehavior, PanelLevel, StyleMask, WebviewWindowExt};
        let Some(window) = app.get_webview_window(CAPSULE) else {
            return;
        };
        match window.to_panel::<CapsulePanel>() {
            Ok(panel) => {
                panel.set_level(PanelLevel::Status.value());
                let _ = panel.add_style_mask(StyleMask::empty().nonactivating_panel().value());
                panel.set_collection_behavior(
                    CollectionBehavior::new().can_join_all_spaces().full_screen_auxiliary().stationary().value(),
                );
                panel.set_has_shadow(false);
                panel.set_opaque(false);
            }
            Err(error) => log::warn!("capsule stays a normal window: {error}"),
        }
    }
    #[cfg(not(target_os = "macos"))]
    let _ = app;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_capsule_sits_at_the_bottom_centre_of_its_screen() {
        // a 1512×982 point MacBook with its menu bar and Dock, and a 1920×1080 screen right of it
        assert_eq!(bottom_centre((0.0, 33.0), (1512.0, 869.0), 1.0), (566.0, 818.0));
        assert_eq!(bottom_centre((1512.0, 25.0), (1920.0, 1055.0), 1.0), (2282.0, 996.0));
        // in pixels, as Windows and Linux place it, on a screen at 150 %
        assert_eq!(bottom_centre((0.0, 0.0), (2880.0, 1800.0), 1.5), (1155.0, 1674.0));
    }

    #[test]
    fn the_pointer_is_found_in_the_capsule_on_every_kind_of_screen() {
        // macOS: the window in points, the pointer in pixels of a Retina screen
        let retina = Place { corner: (566.0, 818.0), scale: 1.0, pointer: 2.0 };
        assert_eq!(retina.in_capsule((1512.0, 1692.0)), (190.0, 28.0));
        // Windows at 150 %: both in pixels
        let scaled = Place { corner: (1155.0, 1674.0), scale: 1.5, pointer: 1.0 };
        assert_eq!(scaled.in_capsule((1440.0, 1716.0)), (190.0, 28.0));
    }
}
