use std::path::PathBuf;

use serde::{Deserialize, Serialize};

use crate::error::Result;
use crate::paths::default_vault_path;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Theme {
    #[default]
    System,
    Light,
    Dark
}

// Limits for numbers. They are valid, even if someone edits the file by hand
const AUTO_LOCK_RANGE: (u32, u32) = (1, 1440);  // 1 Minute to 24 Hours
const CLIPBOARD_RANGE: (u32, u32) = (5, 300);   // 5 bis 300 Sekunden

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]   // Missing fields in the file get a default value
pub struct Settings {
    /// Own Save Path of the Vault. 'None' = Default Path of the System
    pub vault_path: Option<PathBuf>,
    /// After so many minutes the vault gets locked
    pub auto_lock_minutes: u32,
    /// After so many seconds a password in the clipboard gets deleted
    pub clipboard_clear_seconds: u32,
    pub theme: Theme,
    /// Browser Extension is allowed to ask for Access Data. Default: off
    pub browser_integration: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            vault_path: None,
            auto_lock_minutes: 5,
            clipboard_clear_seconds: 30,
            theme: Theme::System,
            browser_integration: false,
        }
    }
}

impl Settings {
    /// Forces number values to reasonable limits
    pub fn sanitize(&mut self) {
        self.auto_lock_minutes = self
            .auto_lock_minutes
            .clamp(AUTO_LOCK_RANGE.0, AUTO_LOCK_RANGE.1);
        self.clipboard_clear_seconds = self
            .clipboard_clear_seconds
            .clamp(CLIPBOARD_RANGE.0, CLIPBOARD_RANGE.1);
    }

    /// The real usable vault path:
    /// the chosen one or (if not set) the default path
    pub fn effective_vault_path(&self) -> Result<PathBuf> {
        match &self.vault_path {
            Some(p) => Ok(p.clone()),
            None => default_vault_path(),
        }
    }
}