// Prevents an extra command line window in release build
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod autotype;
mod bridge;
mod clipboard;
mod commands;
mod state;
mod hostsetup;

use std::time::Duration;

use app_settings::{Settings, SettingsStore};
use state::AppState;
use tauri::{Emitter, Manager, WindowEvent};
use tauri_plugin_global_shortcut::{Code, GlobalShortcutExt, Modifiers, Shortcut, ShortcutState};

/// Gets the window to the front and says the UI, the search should focused
fn bring_to_front(app: &tauri::AppHandle) {
    if let Some(window) = app.get_webview_window("main") {
        let _ = window.unminimize();
        let _ = window.show();
        let _ = window.set_focus();
    }
    let _ = app.emit("quick-open", ());
}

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
        .plugin(tauri_plugin_updater::Builder::new().build())
        .plugin(
            tauri_plugin_global_shortcut::Builder::new()
                .with_handler(|app, _shortcut, event| {
                    if event.state() == ShortcutState::Pressed {
                        bring_to_front(app);
                    }
                })
                .build(),
        )
        .manage(AppState::new(settings))
        .setup(|app| {
            // Auto Lock: Check all 5 seconds if the inactivity steps over the limit
            let handle = app.handle().clone();
            
            hostsetup::refresh();

            if let Err(e) = bridge::start(app.handle().clone()) {
                eprintln!("Browser-Connection cannot be launched: {e}");
            }

            // Strg+Alt+Shift+K. Three modificators, so they are unlikely to
            // collision with other Progarms
            let hotkey = Shortcut::new(
                Some(Modifiers::CONTROL | Modifiers::ALT | Modifiers::SHIFT),
                Code::KeyK,
            );
            if let Err(e) = app.global_shortcut().register(hotkey) {
                eprintln!("Shortcut couldn't be registered: {e}");
            }

            std::thread::spawn(move || loop {
                std::thread::sleep(Duration::from_secs(5));
                let state = handle.state::<AppState>();

                let limit = match state.settings.lock() {
                    Ok(s) => Duration::from_secs(u64::from(s.auto_lock_minutes) * 60),
                    Err(_) => continue,
                };
                let idle = match state.last_activity.lock() {
                    Ok(t) => t.elapsed(),
                    Err(_) => continue,
                };

                if idle >= limit && state.lock_now() {
                    // The UI moves to the unlock screen
                    let _ = handle.emit("vault-locked", ());
                }
            });
            Ok(())
        })
        .on_window_event(|window, event| {
            let state = window.app_handle().state::<AppState>();
            match event {
                // Minimizing fires a resize event
                WindowEvent::Resized(_) => {
                    if window.is_minimized().unwrap_or(false) && state.lock_now() {
                        let _ = window.app_handle().emit("vault-locked", ());
                    }
                }
                // after closing nothing secret should remain in the clipboard
                WindowEvent::CloseRequested { .. } | WindowEvent::Destroyed => {
                    state.wipe_clipboard();
                    browser_link::remove_bridge_info();
                }
                _ => {}
            }
        })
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
            commands::use_vault_file,
            commands::copy_secret,
            commands::touch_activity,
            commands::answer_browser_approval,
            commands::auto_type,
            commands::app_version,
            commands::check_update,
            commands::install_update,
            commands::setup_browser,
        ])
        .run(tauri::generate_context!())
        .expect("Error while starting the App");
}