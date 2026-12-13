use std::collections::HashMap;
use std::sync::Mutex;
use std::time::Instant;

use app_settings::Settings;
use vault_core::Vault;
use zeroize::Zeroizing;

use crate::clipboard;

/// Remembers, what we put into the clipboard last
#[derive(Default)]
pub struct ClipState {
    /// Will be incremented at each copy. An old Delete Timer can recognize this way,
    /// that there was a newer copy process
    pub generation: u64,
    pub value: Option<Zeroizing<String>>,
}

/// Which Websites are now allowed to read access data
#[derive(Default)]
pub struct BrowserAccess {
    /// Host -> Time, until the Approval is valid
    pub approved: HashMap<String, Instant>,
    /// Host -> Rejected until.
    pub denied: HashMap<String, Instant>,
    /// Open Request, that needs to be answered
    pub pending: Option<(String, Instant)>,
}

/// Will be managed by Tauri and accessible to every command
pub struct AppState {
    pub settings: Mutex<Settings>,
    /// 'None' = locked, 'Some' = unlocked (Key and Data in Memory)
    pub vault: Mutex<Option<Vault>>,
    /// Time of the last User Activity (for Auto-Lock)
    pub last_activity: Mutex<Instant>,
    pub clipboard: Mutex<ClipState>,
    pub browser: Mutex<BrowserAccess>,
}

impl AppState {
    pub fn new(settings: Settings) -> Self {
        Self {
            settings: Mutex:: new(settings),
            vault: Mutex::new(None),
            last_activity: Mutex::new(Instant::now()),
            clipboard: Mutex::new(ClipState::default()),
            browser: Mutex::new(BrowserAccess::default()),
        }
    }

    /// Announces: "User was active now"
    pub fn touch(&self) {
        if let Ok(mut t) = self.last_activity.lock() {
            *t = Instant::now();
        }
    }

    /// Locks the Vault and emties the Clipboard.
    /// Returns 'true' if the vault was unlocked before
    pub fn lock_now(&self) -> bool {
        // The Throwing away of the vault overwrites the key in the Memory (Zeroizing)
        let was_unlocked = self
            .vault
            .lock()
            .map(|mut v| v.take().is_some())
            .unwrap_or(false);
        self.wipe_clipboard();
        if let Ok(mut b) = self.browser.lock() {
            *b = BrowserAccess::default();
        }
        was_unlocked
    }

    /// Emties the Clipboard instantly (if a value is inside)
    pub fn wipe_clipboard(&self) {
        if let Ok(mut c) = self.clipboard.lock() {
            if let Some(v) = c.value.take() {
                clipboard::clear_if_unchanged(&v);
            }
            c.generation += 1;  // invalidates already running delete timers
        }
    }
}