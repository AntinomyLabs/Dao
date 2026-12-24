//! Which clicks the capsule takes: those on the pill. Its window is larger, for the shadow and for
//! longer messages, and with a page in it a window gets every click within its bounds, also where
//! it is see-through. What lies below there could not be clicked.
//!
//! Linux can be told which part of a window takes clicks. macOS and Windows know only all of it or
//! none, so while the capsule shows, that is changed as the pointer comes onto the pill and leaves.

use std::sync::{Mutex, PoisonError};

use tauri::AppHandle;

use super::CAPSULE_SIZE;

/// The pill's width and height in logical pixels, as while it listens until the page says more.
static PILL: Mutex<(f64, f64)> = Mutex::new((172.0, 33.0));

/// The page tells whenever the pill has another size.
pub fn set_pill(app: &AppHandle, size: (f64, f64)) {
    *PILL.lock().unwrap_or_else(PoisonError::into_inner) = size;
    #[cfg(target_os = "linux")]
    shape::to_pill(app, size);
    #[cfg(not(target_os = "linux"))]
    let _ = app;
}

/// `point` is on the pill, both counted from the window's top left corner in logical pixels. The
/// pill is in the middle of it, and its ends are round.
#[cfg_attr(target_os = "linux", allow(dead_code))]
fn is_on_pill(point: (f64, f64), pill: (f64, f64)) -> bool {
    let radius = pill.1 / 2.0;
    let across = (point.0 - CAPSULE_SIZE.0 / 2.0).abs() - (pill.0 / 2.0 - radius);
    let down = point.1 - CAPSULE_SIZE.1 / 2.0;
    across.max(0.0).hypot(down) <= radius
}

#[cfg(target_os = "linux")]
mod shape {
    use gtk::cairo::{RectangleInt, Region};
    use gtk::prelude::WidgetExt;
    use tauri::{AppHandle, Manager};

    use super::super::{CAPSULE, CAPSULE_SIZE, on_main_thread};

    pub fn to_pill(app: &AppHandle, (width, height): (f64, f64)) {
        on_main_thread(app, move |app| {
            let window = app.get_webview_window(CAPSULE).and_then(|capsule| capsule.gtk_window().ok());
            let Some(window) = window else { return };
            let (left, top) = ((CAPSULE_SIZE.0 - width) / 2.0, (CAPSULE_SIZE.1 - height) / 2.0);
            let pill = RectangleInt::new(left as i32, top as i32, width.ceil() as i32, height.ceil() as i32);
            window.input_shape_combine_region(Some(&Region::create_rectangle(&pill)));
        });
    }
}

#[cfg(not(target_os = "linux"))]
pub use pointer::{follow, stop};

#[cfg(not(target_os = "linux"))]
mod pointer {
    use std::sync::PoisonError;
    use std::sync::atomic::{AtomicU64, Ordering};
    use std::thread;
    use std::time::Duration;

    use tauri::{AppHandle, Manager};

    use super::super::{CAPSULE, Place, on_main_thread};
    use super::{PILL, is_on_pill};

    /// Sooner than a hand that has reached a button presses it.
    const LOOK_EVERY: Duration = Duration::from_millis(30);

    /// Goes up when the capsule is shown and when it is hidden, which ends the thread of before.
    static SHOWING: AtomicU64 = AtomicU64::new(0);

    /// The capsule is shown at `place`: it takes clicks only while the pointer is on the pill.
    pub fn follow(app: &AppHandle, place: Place) {
        let showing = SHOWING.fetch_add(1, Ordering::SeqCst) + 1;
        let is_current = move || SHOWING.load(Ordering::SeqCst) == showing;
        let app = app.clone();
        let following = thread::Builder::new().name("dao-capsule-clicks".into()).spawn(move || {
            let mut takes_clicks = None;
            while is_current() {
                // Without knowing where the pointer is, better the whole window than no button.
                let on_pill = app.cursor_position().map_or(true, |pointer| {
                    let pill = *PILL.lock().unwrap_or_else(PoisonError::into_inner);
                    is_on_pill(place.in_capsule((pointer.x, pointer.y)), pill)
                });
                if takes_clicks.replace(on_pill) != Some(on_pill) {
                    on_main_thread(&app, move |app| {
                        if let Some(capsule) = app.get_webview_window(CAPSULE).filter(|_| is_current()) {
                            let _ = capsule.set_ignore_cursor_events(!on_pill);
                        }
                    });
                }
                thread::sleep(LOOK_EVERY);
            }
        });
        if let Err(error) = following {
            log::warn!("the capsule takes every click in its window: {error}");
        }
    }

    pub fn stop() {
        SHOWING.fetch_add(1, Ordering::SeqCst);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_pill_takes_clicks() {
        let listening = (172.0, 33.0);
        let on = |x, y| is_on_pill((x, y), listening);
        assert!(on(190.0, 28.0), "its middle");
        assert!(on(120.0, 28.0) && on(260.0, 28.0), "✕ and ✓");
        assert!(!on(100.0, 28.0) && !on(280.0, 28.0), "beside it");
        assert!(!on(190.0, 8.0) && !on(190.0, 48.0), "above and below");
        assert!(!on(105.0, 13.0), "outside its round end");
        assert!(is_on_pill((280.0, 28.0), (364.0, 46.0)), "a message takes more room");
    }
}
