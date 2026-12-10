use std::sync::Mutex;

use app_settings::Settings;
use vault_core::Vault;

/// Will be managed by Tauri and accessible to every command
pub struct AppState {
    pub settings: Mutex<Settings>,
    /// 'None' = locked, 'Some' = unlocked (Key and Data in Memory)
    pub vault: Mutex<Option<Vault>>,
}

impl AppState {
    pub fn new(settings: Settings) -> Self {
        Self {
            settings: Mutex:: new(settings),
            vault: Mutex::new(None),
        }
    }
}