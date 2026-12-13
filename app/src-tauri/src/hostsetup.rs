use std::fs;
use std::path::PathBuf;
use std::process::Command;

const HOST_FILE: &str = if cfg!(windows) { "browser-host.exe" } else { "browser-host" };

fn err<E: std::fmt::Display>(e: E) -> String {
    e.to_string()
}

/// The delivered Program lies next to the app
/// (Development: target/debug, installed: Installation Folder)
fn source() -> Result<PathBuf, String> {
    let exe = std::env::current_exe().map_err(err)?;
    let path = exe
        .parent()
        .ok_or("Program Folder not found")?
        .join(HOST_FILE);
    if path.is_file() {
        Ok(path)
    } else {
        Err(format!("{HOST_FILE} wasn't found next to the application"))
    }
}

/// Hard coded place of Copy: the same File Folder like the connection file
fn target() -> Result<PathBuf, String> {
    let bridge = app_settings::default_bridge_path().map_err(err)?;
    Ok(bridge
        .parent()
        .ok_or("File Folder not found")?
        .join(HOST_FILE))
}

/// Copies the Host to a stable place and registers it inside of the browsers
pub fn install() -> Result<(), String> {
    let src = source()?;
    let dst = target()?;
    if let Some(dir) = dst.parent() {
        fs::create_dir_all(dir).map_err(err)?;
    }
    fs::copy(&src, &dst).map_err(err)?;

    let mut cmd = Command::new(&dst);
    cmd.arg("--install");
    #[cfg(windows)]
    {
        // No short visibility of console window
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x0800_0000);
    }
    let out = cmd.output().map_err(err)?;
    if out.status.success() {
        Ok(())
    } else {
        Err(String::from_utf8_lossy(&out.stderr).trim().to_string())
    }
}

/// After successful App-Update: update existing copy to the newest status
/// Errors are not interesting (e.g. when the Browser is using the Host right now)
pub fn refresh() {
    if let (Ok(src), Ok(dst)) = (source(), target()) {
        if dst.is_file() {
            let _ = fs::copy(src, dst);
        }
    }
}