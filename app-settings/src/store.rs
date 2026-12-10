use std::fs;
use std::io::ErrorKind;
use std::path::PathBuf;

use crate::error::Result;
use crate::paths::default_settings_path;
use crate::settings::Settings;

pub struct SettingsStore {
    path: PathBuf,
}

impl SettingsStore {
    /// Store with free chosable path (good for tests)
    pub fn new(path: PathBuf) -> Self {
        Self { path }
    }

    /// Store at the Default Folder of the OS
    pub fn at_default_location() -> Result<Self> {
        Ok(Self::new(default_settings_path()?))
    }

    pub fn path(&self) -> &PathBuf {
        &self.path
    }

    /// Loads the settings. If the file doesn't exists (first start)
    /// the default values will be returned
    pub fn load(&self) -> Result<Settings> {
        let text = match fs::read_to_string(&self.path) {
            Ok(t) => t,
            Err(e) if e.kind() == ErrorKind::NotFound => return Ok(Settings::default()),
            Err(e) => return Err(e.into()),
        };
        let mut settings: Settings = toml::from_str(&text)?;
        settings.sanitize();
        Ok(settings);
    }

    /// Saves atomic: first in a temporary file, the rename
    pub fn save(&self, settings: &Settings) -> Result<()> {
        if let Some(parent) = self.path.parent() {
            fs::create_dir_all(parent)?;
        }
        let mut clean = settings.clone();
        clean.sanitize();

        let text = toml::to_string_pretty(&clean)?;
        let tmp = self.path.with_extension("toml.tmp");
        fs::write(&tmp, text)?;
        fs::rename(&tmp, &self.path)?;
        Ok(())
    }
}