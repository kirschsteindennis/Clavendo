use std::fs;
use std::io::{self, Write};
use std::path::PathBuf;

use serde::{Deserialize, Serialize};

/// Content of the connection file: under which port runs the app and which token is valid?
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BridgeInfo {
    pub port: u16,
    pub token: String,
}

fn bridge_path() -> io::Result<PathBuf> {
    app_settings::default_bridge_path()
        .map_err(|e| io::Error::new(io::ErrorKind::NotFound, e.to_string()))
}

/// Writes the file, so only the own user can read it
pub fn write_bridge_info(info: &BridgeInfo) -> io::Result<()> {
    let path = bridge_path()?;
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    // Delete old file first: File Rights only valid while creating
    let _ = fs::remove_file(&path);

    let text = serde_json::to_string(info)?;
    let mut options = fs::OpenOptions::new();
    options.write(true).create_new(true);

    // macOS and Linux: only user can read and write (chmod 600)
    // Under Windows the File inherits the rights of the user folder (only you)
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(0o600);
    }

    let mut file = options.open(&path)?;
    file.write_all(text.as_bytes())
}

pub fn read_bridge_info() -> io::Result<BridgeInfo> {
    let text = fs::read_to_string(bridge_path()?)?;
    serde_json::from_str(&text).map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e))
}

/// Clean up after closing. Errors don't matter here
pub fn remove_bridge_info() {
    if let Ok(path) = bridge_path() {
        let _ = fs::remove_file(path);
    }
}