use std::sync::mpsc;
use std::time::Duration;

use enigo::{Direction, Enigo, Key, Keyboard, Settings};
use tauri::{AppHandle, Manager};
use zeroize::Zeroizing;

/// One Step in the Input. Secrets lay in 'Zeroizing'
pub enum Step {
    Text(Zeroizing<String>),
    Tab,
}

fn err<E: std::fmt::Display>(e: E) -> String {
    e.to_string()
}

/// Types all Steps one after another in the active window
fn type_steps(steps: Vec<Step>) -> Result<(), String> {
    let mut enigo = Enigo::new(&Settings::default()).map_err(err)?;
    for step in steps {
        match step {
            Step::Text(text) => enigo.text(&text).map_err(err)?,
            Step::Tab => enigo.key(Key::Tab, Direction::Click).map_err(err)?,
        }
        // Short break, so slower Applications can keep up
        std::thread::sleep(Duration::from_millis(50));
    }
    Ok(())
}

/// Hides the Window, waits, types and then unhides it
/// Needs to run in a background thread, because it sleeps
pub fn run(app: AppHandle, steps: Vec<Step>, delay: Duration) -> Result<(), String> {
    let window = app.get_webview_window("main");
    if let Some(w) = &window {
        // hide() instead of minimize(): Minimizing would lock a vault
        let _ = w.hide();
    }
    std::thread::sleep(delay);

    // Typing runs in the main thread, since macOS requires it for Keyboard Functionality
    let (tx, rx) = mpsc::channel();
    let result = match app.run_on_main_thread(move || {
        let _ = tx.send(type_steps(steps));
    }) {
        Ok(()) => rx
            .recv()
            .unwrap_or_else(|_| Err("Input failed".to_string())),
        Err(e) => Err(err(e)),
    };

    if let Some(w) = &window {
        let _ = w.show();
        let _ = w.set_focus();
    }
    result
}