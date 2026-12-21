//! The two windows and the tray icon. Both windows are created at launch from
//! tauri.conf.json and only ever shown and hidden, so they appear instantly.

use tauri::menu::{Menu, MenuItem, PredefinedMenuItem};
use tauri::tray::TrayIconBuilder;
use tauri::{AppHandle, Manager, PhysicalPosition, WindowEvent};

use crate::state::AppState;

const MAIN: &str = "main";
const CAPSULE: &str = "capsule";
/// Gap between the capsule's window and the bottom of the screen (above the Dock), in logical
/// pixels. The pill sits 11 more above it, in the window's see-through margin.
const CAPSULE_BOTTOM_GAP: f64 = 28.0;

pub fn setup(app: &AppHandle) -> tauri::Result<()> {
    make_capsule_a_panel(app);
    setup_tray(app)?;
    if let Some(main) = app.get_webview_window(MAIN) {
        // Closing the main window hides it; the app keeps running in the tray.
        let window = main.clone();
        main.on_window_event(move |event| {
            if let WindowEvent::CloseRequested { api, .. } = event {
                api.prevent_close();
                let _ = window.hide();
            }
        });
    }
    show_main(app);
    Ok(())
}

pub fn show_main(app: &AppHandle) {
    if let Some(main) = app.get_webview_window(MAIN) {
        let _ = main.show();
        let _ = main.unminimize();
        let _ = main.set_focus();
    }
}

/// Shows the capsule at the bottom centre of the screen the pointer is on, without taking
/// focus from the app being dictated into. Safe to call from any thread.
pub fn show_capsule(app: &AppHandle) {
    let Some(capsule) = app.get_webview_window(CAPSULE) else {
        return;
    };
    let position = capsule_position(app, &capsule);
    on_main_thread(app, move |app| {
        if let Some(position) = position {
            let _ = capsule.set_position(position);
        }
        #[cfg(target_os = "macos")]
        {
            use tauri_nspanel::ManagerExt;
            if let Ok(panel) = app.get_webview_panel(CAPSULE) {
                panel.order_front_regardless();
                return;
            }
        }
        let _ = capsule.show();
    });
}

/// Safe to call from any thread.
pub fn hide_capsule(app: &AppHandle) {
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

fn capsule_position(app: &AppHandle, capsule: &tauri::WebviewWindow) -> Option<PhysicalPosition<i32>> {
    let pointer = app.cursor_position().ok()?;
    let monitor = app
        .monitor_from_point(pointer.x, pointer.y)
        .ok()
        .flatten()
        .or_else(|| capsule.primary_monitor().ok().flatten())?;
    let area = monitor.work_area();
    let size = capsule.outer_size().ok()?;
    let gap = (CAPSULE_BOTTOM_GAP * monitor.scale_factor()) as i32;
    Some(PhysicalPosition::new(
        area.position.x + (area.size.width as i32 - size.width as i32) / 2,
        area.position.y + area.size.height as i32 - size.height as i32 - gap,
    ))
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

fn setup_tray(app: &AppHandle) -> tauri::Result<()> {
    let open = MenuItem::with_id(app, "open", "Open 道", true, None::<&str>)?;
    let dictate = MenuItem::with_id(app, "dictate", "Start or stop dictation", true, None::<&str>)?;
    let quit = MenuItem::with_id(app, "quit", "Quit 道", true, None::<&str>)?;
    let separator = PredefinedMenuItem::separator(app)?;
    let menu = Menu::with_items(app, &[&open, &dictate, &separator, &quit])?;
    let mut tray = TrayIconBuilder::with_id("dao").menu(&menu).tooltip("道");
    // macOS menu bar: the mark in black on clear, which the system tints for light and dark menus
    #[cfg(target_os = "macos")]
    {
        let mark = tauri::image::Image::from_bytes(include_bytes!("../icons/tray-template.png"))?;
        tray = tray.icon_templated(mark);
    }
    #[cfg(not(target_os = "macos"))]
    if let Some(icon) = app.default_window_icon() {
        tray = tray.icon(icon.clone());
    }
    tray.on_menu_event(|app, event| match event.id.as_ref() {
        "open" => show_main(app),
        "dictate" => app.state::<AppState>().dictations.toggle(),
        "quit" => app.exit(0),
        _ => {}
    })
    .build(app)?;
    Ok(())
}
