// Prevents an extra command line window in release build
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod commands;
mod state;

use app_settings::{Settings, SettingsStore};
use state::AppState;

fn main() {
    // Load Settings on start. On Errors (e.g. corrupt file)
    // we start with default values, but don't overwrite the file
    let settings = SettingsStore::at_default_location()
        .and_then(|store| store.load())
        .unwrap_or_else(|e| {
            eprintln!("Settings cannot be loaded: {e}");
            Settings::default()
        });
    
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .manage(AppState::new(settings))
        .invoke_handler(tauri::generate_handler![
            commands::get_status,
            commands::create_vault,
            commands::unlock_vault,
            commands::lock_vault,
            commands::list_entries,
            commands::get_password,
            commands::save_entry,
            commands::delete_entry,
            commands::generate_password,
            commands::get_settings,
            commands::save_preferences,
            commands::move_vault,
            commands::use_vault_file
        ])
        .run(tauri::generate_context!())
        .expect("Error while starting the App");
}