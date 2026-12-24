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
mod tray;
mod windows;

use tauri::{Manager, RunEvent};

use session::Dictations;
use state::{AppState, Dirs};

fn main() {
    // Before anything else: from the first thread on, the environment may not be changed.
    // SAFETY: nothing ran before this, so this is the only thread.
    unsafe { speech::local::rest_when_idle() };
    // Before any of 道's files is touched, which the one that runs already may be writing.
    let Some(only_one) = platform::instance::claim() else { return };
    #[cfg(target_os = "linux")]
    windows::prefer_x11();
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
            commands::retry_dictation,
            commands::get_dictionary,
            commands::get_suggestions,
            commands::accept_suggestion,
            commands::dismiss_suggestion,
            commands::add_term,
            commands::remove_term,
            commands::list_models,
            commands::download_model,
            commands::delete_model,
            commands::cancel_download,
            commands::list_input_devices,
            commands::get_app_info,
            commands::record_hotkey,
            commands::stop_recording_hotkey,
            commands::get_default_prompt,
            commands::list_llm_providers,
            commands::list_online_models,
            commands::get_dictation_state,
            commands::toggle_dictation,
            commands::finish_dictation,
            commands::cancel_dictation,
            commands::take_back_dictation,
            commands::practise_rewrite,
            commands::set_tray_words,
            commands::set_pill_size,
            commands::change_language,
        ])
        .setup(move |app| {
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
            // What a download left when 道 quit in the middle. Before there is a window to start
            // another from, whose file would go with it.
            speech::local::clean_up(&dirs.models);
            // Sound that a crash in the middle of a recording left off.
            platform::quiet::undo_leftover(&dirs.config);
            app.manage(AppState::load(dirs, Dictations::new(handle.clone())));
            app.state::<AppState>().read_launch_at_login();
            tray::setup(handle)?;
            windows::setup(handle);
            // Opened by the system at login, 道 waits in the tray until it is wanted, or until it
            // needs something: without its permissions it would sit there deaf.
            if !platform::login::opened_at_login() || !permissions::all_granted() {
                windows::show_main(handle);
            }
            let shown_in = handle.clone();
            only_one.when_opened_again(move || windows::show_main(&shown_in));
            platform::focus::prepare(app.state::<AppState>().slow_apps().ids());
            hotkey::listen(handle);
            permissions::watch(handle);
            // Load the on-device model now, so the first dictation does not wait for it.
            let app = handle.clone();
            std::thread::spawn(move || {
                let state = app.state::<AppState>();
                state.recognizers.preload(&state.settings(), &state.dirs.models);
            });
            // On a thread of its own: the keychain may ask the user, and the model should not
            // wait for the answer.
            let app = handle.clone();
            std::thread::spawn(move || {
                let settings = app.state::<AppState>().settings();
                keys::sort_old_llm_keys(settings.llm_server());
            });
            Ok(())
        })
        .build(tauri::generate_context!())
        .expect("道 failed to start");

    app.run(|app, event| match event {
        // Clicking the Dock icon brings the main window back.
        #[cfg(target_os = "macos")]
        RunEvent::Reopen { .. } => windows::show_main(app),
        // What was spoken and not typed yet waits in History for the next launch.
        RunEvent::Exit => {
            app.state::<AppState>().keep_unfinished();
            platform::quiet::end();
        }
        _ => {}
    });
}
