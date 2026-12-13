use std::path::PathBuf;

use directories::ProjectDirs;

use crate::error::{Result, SettingsError};

const APP_NAME: &str = "Clavendo";

fn project_dirs() -> Result<ProjectDirs> {
    // Empty strings for qualifier and organisation: Folder just means Clavendo
    ProjectDirs::from("", "", APP_NAME).ok_or(SettingsError::NoHomeDir)
}

/// Default Path in the Settings File
pub fn default_settings_path() -> Result<PathBuf> {
    Ok(project_dirs()?.config_dir().join("settings.toml"))
}

/// Default for the Vault-File, if the User hasn't chosen an own path
pub fn default_vault_path() -> Result<PathBuf> {
    Ok(project_dirs()?.data_dir().join("vault.rpwm"))
}

/// File, that matches Desktop-App and Browser-Host (Port + Token)
/// It lives in the local Datapath of the Users and will not be synchonized
pub fn default_bridge_path() -> Result<PathBuf> {
    Ok(project_dirs()?.data_local_dir().join("bridge.json"))
}