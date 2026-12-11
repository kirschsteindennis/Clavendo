use arboard::Clipboard;

fn err<E: std::fmt::Display>(e: E) -> String {
    e.to_string()
}

/// Windows: The Entry should not be in the History (Win+V) and not in the cloud
#[cfg(windows)]
fn put(cb: &mut Clipboard, text: &str) -> Result<(), arboard::Error> {
    use arboard::SetExtWindows;
    cb.set()
        .exclude_from_history()
        .exclude_from_cloud()
        .text(text.to_owned())
}

#[cfg(not(windows))]
fn put(cb: &mut Clipboard, text: &str) -> Result<(), arboard::Error> {
    cb.set_text(text.to_owned())
}

pub fn set_text(text: &str) -> Result<(), String> {
    let mut cb = Clipboard::new().map_err(err)?;
    put(&mut cb, text).map_err(err)
}

/// Empties the Clipboard only, if there stands 'expected' exactly
pub fn clear_if_unchanged(expected: &str) {
    if let Ok(mut cb) = Clipboard::new() {
        let unchanged = cb.get_text().map(|t| t == expected).unwrap_or(false);
        if unchanged {
            let _ = cb.clear();
        }
    }
}