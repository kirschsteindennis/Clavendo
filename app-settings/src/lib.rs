pub mod error;
pub mod paths;
pub mod settings;
pub mod store;

pub use error::{Result, SettingsError};
pub use paths::{default_bridge_path, default_settings_path, default_vault_path};
pub use settings::{Settings, Theme};
pub use store::SettingsStore;

#[cfg(test)]
mod tests;
