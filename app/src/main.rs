// Prevents an extra console window on Windows in release builds.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod catalogs;
mod checks;
mod commands;
mod events;
mod files;
mod hotkey;
mod keys;
mod learning;
mod logging;
mod models;
mod permissions;
mod recognizers;
mod session;
mod settings;
mod state;
mod stores;
mod windows;

use tauri::{Manager, RunEvent};

use session::Dictations;
use state::{AppState, Dirs};

fn main() {
    let builder = tauri::Builder::default();
    #[cfg(target_os = "macos")]
    let builder = builder.plugin(tauri_nspanel::init());
    let app = builder
        .invoke_handler(tauri::generate_handler![
            commands::get_settings,
            commands::update_settings,
            commands::get_key_status,
            commands::set_key,
            commands::check_language_model,
            commands::check_recognition_key,
            commands::get_permissions,
            commands::request_permission,
            commands::get_history,
            commands::delete_history_item,
            commands::clear_history,
            commands::get_dictionary,
            commands::get_suggestions,
            commands::accept_suggestion,
            commands::dismiss_suggestion,
            commands::add_term,
            commands::remove_term,
            commands::list_models,
            commands::download_model,
            commands::delete_model,
            commands::list_input_devices,
            commands::get_app_info,
            commands::record_hotkey,
            commands::get_default_prompt,
            commands::list_llm_providers,
            commands::list_online_models,
            commands::toggle_dictation,
            commands::finish_dictation,
            commands::cancel_dictation,
        ])
        .setup(|app| {
            let handle = app.handle();
            let paths = app.path();
            if let Ok(dir) = paths.app_log_dir() {
                logging::init(&dir);
            }
            let dirs = Dirs {
                config: paths.app_config_dir()?,
                models: paths.app_data_dir()?.join("models"),
                cache: paths.app_cache_dir()?,
            };
            app.manage(AppState::load(dirs, Dictations::new(handle.clone())));
            windows::setup(handle)?;
            hotkey::listen(handle);
            permissions::watch(handle);
            // Load the on-device model now, so the first dictation does not wait for it.
            let handle = handle.clone();
            std::thread::spawn(move || {
                let state = handle.state::<AppState>();
                state.recognizers.preload(&state.settings(), &state.dirs.models);
            });
            Ok(())
        })
        .build(tauri::generate_context!())
        .expect("道 failed to start");

    app.run(|app, event| {
        // Clicking the Dock icon brings the main window back.
        #[cfg(target_os = "macos")]
        if let RunEvent::Reopen { .. } = event {
            windows::show_main(app);
        }
        #[cfg(not(target_os = "macos"))]
        let _ = (app, event);
    });
}
