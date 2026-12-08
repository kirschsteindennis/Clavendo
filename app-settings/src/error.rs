use thiserror::Error;

#[derive(Debug, Error)]
pub enum SettingsError {
    #[error("Couldn't determine default folder of the system")]
    NoHomeDir,

    #[error("File Error: {0}")]
    Io(#[from] std::io::Error),

    #[error("Settingsfile is invalid: {0}")]
    Parse(#[from] toml::de::Error),

    #[error("Settings couldn't be serialized: {0}")]
    Serialize(#[from] toml::ser::Error),
}

pub type Result<T> = std::result::Result<T, SettingsError>;