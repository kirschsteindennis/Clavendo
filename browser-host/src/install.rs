use std::io;
use std::path::Path;

use serde_json::json;

/// Needs to match with HOST in popup.js
pub const HOST_NAME: &str = "de.clavendo.host";
/// Needs to match with the Gecko-ID in manifest.json.
pub const FIREFOX_ID: &str = "clavendo.identifier.common";
/// ID of the Chrome/Edge-Extension (results from the "key" in the manifest.json)
pub const DEFAULT_CHROME_ID: &str = "nhehheljeikjfjdejgdpdahkdhogfmic";

/// Manifest for Chrome and Edge: Only the Extension with this ID can start us
fn chromium_manifest(exe: &Path, extension_id: &str) -> String {
    let manifest = json!({
        "name": HOST_NAME,
        "description": "Clavendo Browser-Connection",
        "path": exe.display().to_string(),
        "type": "stdio",
        "allowed_origins": [format!("chrome-extension://{extension_id}/")],
    });
    serde_json::to_string_pretty(&manifest).unwrap_or_default()
}

/// Manifest for Firefox: It uses "allowed_extensions" instead of "allowed_origins"
fn firefox_manifest(exe: &Path) -> String {
    let manifest = json!({
        "name": HOST_NAME,
        "description": "Clavendo Browser-Connection",
        "path": exe.display().to_string(),
        "type": "stdio",
        "allowed_extensions": [FIREFOX_ID],
    });
    serde_json::to_string_pretty(&manifest).unwrap_or_default()
}

/// Chrome-IDs always use exactly 32 Characters from a to p
fn valid_chrome_id(id: &str) -> bool {
    id.len() == 32 && id.chars().all(|c| ('a'..='p').contains(&c))
}

pub fn install(chrome_id: &str) -> io::Result<()> {
    if !valid_chrome_id(chrome_id) {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "The Chrome-Extension-ID needs to consist of exactly 32 letters (a to p)",
        ));
    }
    let exe = std::env::current_exe()?;
    platform::install(&exe, chrome_id)
}

pub fn unintall() -> io::Result<()> {
    platform::uninstall()
}

// === Windows ===

#[cfg(windows)]
mod platform {
    use std::fs;
    use std::io;
    use std::path::{Path, PathBuf};
    use std::process::Command;

    use super::{chromium_manifest, firefox_manifest, HOST_NAME};

    /// (Displayname, is Firefox, Registry Path)
    const BROWSERS: [(&str, bool, &str); 3] = [
        ("Chrome", false, r"Software\Google\Chrome\NativeMessagingHosts"),
        ("Edge", false, r"Software\Microsoft\Edge\NativeMessagingHosts"),
        ("Firefox", true, r"Software\Mozilla\NativeMessagingHosts"),
    ];

    /// The Manifest-Files exist next to program runtime
    fn manifest_file(exe: &Path, browser: &str) -> PathBuf {
        let dir = exe.parent().unwrap_or(Path::new("."));
        dir.join(format!("{HOST_NAME}.{}.json", browser.to_lowercase()))
    }

    pub fn install(exe: &Path, chrome_id: &str) -> io::Result<()> {
        for (name, is_firefox, key) in BROWSERS {
            let file = manifest_file(exe, name);
            let content = if is_firefox {
                firefox_manifest(exe)
            } else {
                chromium_manifest(exe, chrome_id)
            };
            fs::write(&file, content)?;

            // Registry Entry (only for current user, no admin rights needed)
            let status = Command::new("reg")
                .arg("add")
                .arg(format!(r"HKCU\{key}\{HOST_NAME}"))
                .args(["/ve", "/t", "REG_SZ", "/d"])
                .arg(&file)
                .arg("/f")
                .output()?
                .status;
            if !status.success() {
                return Err(io::Error::other(format!("Registry for {name} failed.")));
            }
            println!("{name}: configured");
        }
        Ok(())
    }

    pub fn uninstall() -> io::Result<()> {
        let exe = std::env::current_exe()?;
        for (name, _, key) in BROWSERS {
            let _ = Command::new("reg")
                .arg("delete")
                .arg(format!(r"HKCU\{key}\{HOST_NAME}"))
                .arg("/f")
                .output();
            let _ = fs::remove_file(manifest_file(&exe, name));
            println!("{name}: removed");
        }
        Ok(())
    }
}

// === macOS and Linux ===

#[cfg(not(windows))]
mod platform {
    use std::fs;
    use std::io;
    use std::path::{Path, PathBuf};

    use super::{chromium_manifest, firefox_manifest, HOST_NAME};

    fn home() -> io::Result<PathBuf> {
        std::env::var_os("HOME")
            .map(PathBuf::from)
            .ok_or_else(|| io::Error::new(io::ErrorKind::NotFound, "HOME is not set"))
    }

    /// (Display Name, Is Firefox, Folder for the Manifest File)
    #[cfg(target_os = "macos")]
    fn browsers(home: &Path) -> Vec<(&'static str, bool, PathBuf)> {
        let support = home.join("Library/Application Support");
        vec![
            ("Chrome", false, support.join("Google/Chrome/NativeMessagingHosts")),
            ("Edge", false, support.join("Microsoft Edge/NativeMessagingHosts")),
            ("Firefox", true, support.join("Mozilla/NativeMessagingHosts")),
        ]
    }

    #[cfg(not(target_os = "macos"))]
    fn browsers(home: &Path) -> Vec<(&'static str, bool, PathBuf)> {
        vec![
            ("Chrome", false, home.join(".config/google-chrome/NativeMessagingHosts")),
            ("Chromium", false, home.join(".config/chromium/NativeMessagingHosts")),
            ("Edge", false, home.join(".config/microsoft-edge/NativeMessagingHosts")),
            ("Firefox", true, home.join(".mozilla/native-messaging-hosts")),
        ]
    }

    pub fn install(exe: &Path, chrome_id: &str) -> io::Result<()> {
        for (name, is_firefox, dir) in browsers(&home()?) {
            fs::create_dir_all(&dir)?;
            let content = if is_firefox {
                firefox_manifest(exe)
            } else {
                chromium_manifest(exe, chrome_id)
            };
            fs::write(dir.join(format!("{HOST_NAME}.json")), content)?;
            println!("{name}: configured ({})", dir.display());
        }
        Ok(())
    }

    pub fn uninstall() -> io::Result<()> {
        for (name, _, dir) in browsers(&home()?) {
            let _ = fs::remove_file(dir.join(format!("{HOST_NAME}.json")));
            println!("{name}: removed");
        }
        Ok(())
    }
}