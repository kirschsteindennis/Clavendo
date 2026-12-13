use std::fs;
use std::path::PathBuf;
use std::sync::{Mutex, MutexGuard};
use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Manager, State};
use tauri_plugin_updater::UpdaterExt;
use uuid::Uuid;
use vault_core::{generate, Entry, PasswordOptions, Vault};
use app_settings::{Settings, SettingsStore, Theme};
use zeroize::Zeroizing;

use crate::autotype::{self, Step};
use crate::clipboard;
use crate::hostsetup;
use crate::state::{AppState, BrowserAccess};

const LOCKED: &str = "Der Tresor ist gesperrt.";
const MIN_MASTER_LEN: usize = 12;

// === Helper Functions ===

fn err<E: std::fmt::Display>(e: E) -> String {
    e.to_string()
}

fn lock<T>(m: &Mutex<T>) -> Result<MutexGuard<'_, T>, String> {
    m.lock().map_err(|_| "Interner Fehler".to_string())
}

fn vault_path(state: &AppState) -> Result<PathBuf, String> {
    let settings = lock(&state.settings)?;
    let path = settings.effective_vault_path().map_err(err);
    path
}

fn parse_id(s: &str) -> Result<Uuid, String> {
    Uuid::parse_str(s).map_err(|_| "Ungültige Eintrags-ID".to_string())
}

// === Data Types for the Communication with the UI ===

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Status {
    vault_exists: bool,
    unlocked: bool,
    vault_path: String,
}

/// Entry without Password, will be shown like this in the List
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct EntryView {
    id: String,
    title: String,
    username: String,
    urls: Vec<String>,
    notes: String,
    updated_at: u64,
}

impl From<&Entry> for EntryView {
    fn from(e: &Entry) -> Self {
        Self {
            id: e.id.to_string(),
            title: e.title.clone(),
            username: e.username.clone(),
            urls: e.urls.clone(),
            notes: e.notes.clone(),
            updated_at: e.updated_at,
        }
    }
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EntryInput {
    /// `None` = new Entry
    id: Option<String>,
    title: String,
    username: String,
    password: String,
    urls: Vec<String>,
    notes: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GenOptions {
    length: usize,
    lowercase: bool,
    uppercase: bool,
    digits: bool,
    symbols: bool,
    avoid_ambiguous: bool,
}

// === Commands: Status and Vault ===

#[tauri::command]
pub async fn get_status(state: State<'_, AppState>) -> Result<Status, String> {
    let path = vault_path(&state)?;
    let unlocked = lock(&state.vault)?.is_some();
    Ok(Status {
        vault_exists: path.exists(),
        unlocked,
        vault_path: path.display().to_string(),
    })
}

#[tauri::command]
pub async fn create_vault(
    master_password: String,
    state: State<'_, AppState>,
) -> Result<(), String> {
    if master_password.chars().count() < MIN_MASTER_LEN {
        return Err(format!(
            "The Master Password needs at least {MIN_MASTER_LEN} Characters."
        ));
    }
    let path = vault_path(&state)?;
    if path.exists() {
        return Err("A Vault already exists in this place.".into());
    }
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(err)?;
    }

    let vault = Vault::create(&master_password).map_err(err)?;
    vault.save(&path).map_err(err)?;
    *lock(&state.vault)? = Some(vault);
    state.touch();
    Ok(())
}

#[tauri::command]
pub async fn unlock_vault(
    master_password: String,
    state: State<'_, AppState>,
) -> Result<(), String> {
    let path = vault_path(&state)?;
    let vault = Vault::open(&path, &master_password).map_err(err)?;
    *lock(&state.vault)? = Some(vault);
    state.touch();
    Ok(())
}

#[tauri::command]
pub async fn lock_vault(state: State<'_, AppState>) -> Result<(), String> {
    // The throwing away of the vault overwrites the key in memory (Zeroizing).
    state.lock_now();
    Ok(())
}

// === Commands: Entries ===

#[tauri::command]
pub async fn list_entries(
    query: Option<String>,
    state: State<'_, AppState>,
) -> Result<Vec<EntryView>, String> {
    let guard = lock(&state.vault)?;
    let vault = guard.as_ref().ok_or(LOCKED)?;

    let q = query.unwrap_or_default();
    let q = q.trim();

    let mut views: Vec<EntryView> = if q.is_empty() {
        vault.entries().iter().map(EntryView::from).collect()
    } else {
        vault.search(q).into_iter().map(EntryView::from).collect()
    };
    views.sort_by_key(|v| v.title.to_lowercase());
    Ok(views)
}

#[tauri::command]
pub async fn get_password(id: String, state: State<'_, AppState>) -> Result<String, String> {
    let id = parse_id(&id)?;
    let guard = lock(&state.vault)?;
    let vault = guard.as_ref().ok_or(LOCKED)?;
    vault
        .entries()
        .iter()
        .find(|e| e.id == id)
        .map(|e| e.password.clone())
        .ok_or_else(|| "Eintrag nicht gefunden".to_string())
}

fn fill(entry: &mut Entry, input: &EntryInput) {
    entry.title = input.title.trim().to_owned();
    entry.username = input.username.trim().to_owned();
    entry.password = input.password.clone();
    entry.urls = input.urls.clone();
    entry.notes = input.notes.clone();
}

#[tauri::command]
pub async fn save_entry(
    input: EntryInput,
    state: State<'_, AppState>,
) -> Result<EntryView, String> {
    if input.title.trim().is_empty() {
        return Err("Bitte einen Titel angeben.".into());
    }
    let path = vault_path(&state)?;
    let mut guard = lock(&state.vault)?;
    let vault = guard.as_mut().ok_or(LOCKED)?;

    let entry = match input.id.as_deref() {
        // Change existing Entry
        Some(id_str) => {
            let id = parse_id(id_str)?;
            let mut entry = vault
                .entries()
                .iter()
                .find(|e| e.id == id)
                .cloned()
                .ok_or("Eintrag nicht gefunden")?;
            fill(&mut entry, &input);
            vault.update_entry(entry.clone()).map_err(err)?;
            entry
        }
        // Create new Entry
        None => {
            let mut entry = Entry::new("", "", "");
            fill(&mut entry, &input);
            vault.add_entry(entry.clone());
            entry
        }
    };

    // Every change will be encrypted instantly and saved on the disk
    vault.save(&path).map_err(err)?;
    Ok(EntryView::from(&entry))
}

#[tauri::command]
pub async fn delete_entry(id: String, state: State<'_, AppState>) -> Result<(), String> {
    let id = parse_id(&id)?;
    let path = vault_path(&state)?;
    let mut guard = lock(&state.vault)?;
    let vault = guard.as_mut().ok_or(LOCKED)?;

    vault.remove_entry(id).map_err(err)?;
    vault.save(&path).map_err(err)?;
    Ok(())
}

// === Command: Generator ===

#[tauri::command]
pub async fn generate_password(options: GenOptions) -> Result<String, String> {
    generate(&PasswordOptions {
        length: options.length,
        lowercase: options.lowercase,
        uppercase: options.uppercase,
        digits: options.digits,
        symbols: options.symbols,
        avoid_ambiguous: options.avoid_ambiguous,
    })
    .map_err(err)
}

// === Settings ===

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SettingsView {
    vault_path: String,
    auto_lock_minutes: u32,
    clipboard_clear_seconds: u32,
    theme: Theme,
    browser_integration: bool,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Preferences {
    auto_lock_minutes: u32,
    clipboard_clear_seconds: u32,
    theme: Theme,
    browser_integration: bool,
}

fn settings_view(s: &Settings) -> Result<SettingsView, String> {
    Ok(SettingsView {
        vault_path: s.effective_vault_path().map_err(err)?.display().to_string(),
        auto_lock_minutes: s.auto_lock_minutes,
        clipboard_clear_seconds: s.clipboard_clear_seconds,
        theme: s.theme,
        browser_integration: s.browser_integration,
    })
}

/// Writes the Settings directly to the disk
fn persist(settings: &Settings) -> Result<(), String> {
    SettingsStore::at_default_location()
        .map_err(err)?
        .save(settings)
        .map_err(err)
}

/// Sets a new temporary Vault-Path. The Vault will be locked, cause the
/// unlocked content belongs to the old file
fn apply_vault_path(state: &AppState, new_path: PathBuf) -> Result<SettingsView, String> {
    state.lock_now();
    let mut settings = lock(&state.settings)?;
    settings.vault_path = Some(new_path);
    persist(&settings)?;
    settings_view(&settings)
}

#[tauri::command]
pub async fn get_settings(state: State<'_, AppState>) -> Result<SettingsView, String> {
    let settings = lock(&state.settings)?;
    settings_view(&settings)
}

#[tauri::command]
pub async fn save_preferences(
    prefs: Preferences,
    state: State<'_, AppState>,
) -> Result<SettingsView, String> {
    let mut settings = lock(&state.settings)?;
    settings.auto_lock_minutes = prefs.auto_lock_minutes;
    settings.clipboard_clear_seconds = prefs.clipboard_clear_seconds;
    settings.theme = prefs.theme;
    settings.browser_integration = prefs.browser_integration;
    if !settings.browser_integration {
        // Disabled means: reject all requests instantly
        if let Ok(mut b) = state.browser.lock() {
            *b = BrowserAccess::default();
        }
    }
    settings.sanitize(); // forces reasonable limits
    persist(&settings)?;
    settings_view(&settings)
}

/// Copies the vault to another folder and uses the copy from there on.
/// The ols stays on choice (Backup Copy).
#[tauri::command]
pub async fn move_vault(
    folder: String,
    state: State<'_, AppState>,
) -> Result<SettingsView, String> {
    let old = vault_path(&state)?;
    let file_name = old
        .file_name()
        .map(|n| n.to_os_string())
        .unwrap_or_else(|| "vault.rpwm".into());
    let new = PathBuf::from(folder).join(file_name);

    if new == old {
        return Err("The Vault is already in this folder.".into());
    }
    if new.exists() {
        return Err(
            "In this folder is another file with this name. \
             Use „Use existing Vault“, to open it."
                .into(),
        );
    }
    if old.exists() {
        fs::copy(&old, &new).map_err(err)?;
    }
    apply_vault_path(&state, new)
}

/// Uses an existing Vault-File, e.g. copied from another device.
#[tauri::command]
pub async fn use_vault_file(
    file: String,
    state: State<'_, AppState>,
) -> Result<SettingsView, String> {
    let path = PathBuf::from(file);
    if !path.is_file() {
        return Err("Die ausgewählte Datei existiert nicht.".into());
    }
    apply_vault_path(&state, path)
}

// === Clipboard and Activity ===

/// Copies the Username or Password directly from the vault in the clipboard
/// and empties it after the set time
#[tauri::command]
pub async fn copy_secret(
    id: String,
    field: String,
    app: AppHandle,
    state: State<'_, AppState>,
) -> Result<(), String> {
    let id = parse_id(&id)?;
    let value = {
        let guard = lock(&state.vault)?;
        let vault = guard.as_ref().ok_or(LOCKED)?;
        let entry = vault
            .entries()
            .iter()
            .find(|e| e.id == id)
            .ok_or("Entry not found")?;
        match field.as_str() {
            "password" => entry.password.clone(),
            "username" => entry.username.clone(),
            _ => return Err("Unknown field".into())
        }
    };
    let value = Zeroizing::new(value);
    let seconds = lock(&state.settings)?.clipboard_clear_seconds;

    clipboard::set_text(&value)?;
    let generation = {
        let mut c = lock(&state.clipboard)?;
        c.generation += 1;
        c.value = Some(value);
        c.generation
    };

    // Timer: after reaching 0 empty, but only if there was no newer copy process
    std::thread::spawn(move || {
        std::thread::sleep(Duration::from_secs(u64::from(seconds)));
        let state = app.state::<AppState>();
        if let Ok(mut c) = state.clipboard.lock() {
            if c.generation == generation {
                if let Some(v) = c.value.take() {
                    clipboard::clear_if_unchanged(&v);
                }
            }
        };
    });

    Ok(())
}

/// The UI publishes, that the user is active
#[tauri::command]
pub async fn touch_activity(state: State<'_, AppState>) -> Result<(), String> {
    state.touch();
    Ok(())
}

// === Requests for the Browser ===

const APPROVAL_MINUTES: u64 = 15;
const DENY_SECONDS: u64 = 60;

/// Respond of the User to the Approval-Dialog. This Command is only callable from the
/// App-Window. There is no way over the TCP-Bridge
#[tauri::command]
pub async fn answer_browser_approval(
    allow: bool,
    state: State<'_, AppState>,
) -> Result<(), String> {
    let mut b = lock(&state.browser)?;
    let Some((host, _)) = b.pending.take() else {
        return Err("The Request is timed out".into());
    };
    let now = Instant::now();
    if allow {
        b.approved
            .insert(host, now + Duration::from_secs(APPROVAL_MINUTES * 60));
    } else {
        b.denied
            .insert(host, now + Duration::from_secs(DENY_SECONDS));
    }
    Ok(())
}

// === Auto-Type ===

/// The user has this long, to clock into the target field
const AUTOTYPE_DELAY: Duration = Duration::from_secs(4);

/// Types Access Data in the last active window
/// 'mode': "login" = Username, Tab, Password; "password" = only password
#[tauri::command]
pub async fn auto_type(
    id: String,
    mode: String,
    app: AppHandle,
    state: State<'_, AppState>,
) -> Result<(), String> {
    let id = parse_id(&id)?;
    let (username, password) = {
        let guard = lock(&state.vault)?;
        let vault = guard.as_ref().ok_or(LOCKED)?;
        let entry = vault
            .entries()
            .iter()
            .find(|e| e.id == id)
            .ok_or("Entry not found")?;
        (
            Zeroizing::new(entry.username.clone()),
            Zeroizing::new(entry.password.clone()),
        )
    };

    let steps = match mode.as_str() {
        "login" => vec![Step::Text(username), Step::Tab, Step::Text(password)],
        "password" => vec![Step::Text(password)],
        _ => return Err("Unknown mode".into()),
    };

    state.touch();
    tauri::async_runtime::spawn_blocking(move || autotype::run(app, steps, AUTOTYPE_DELAY))
        .await
        .map_err(err)?
}

// === Updates ===

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateStatus {
    current: String,
    available: Option<String>,
    notes: Option<String>,
}

#[tauri::command]
pub async fn app_version(app: AppHandle) -> Result<String, String> {
    Ok(app.package_info().version.to_string())
}

#[tauri::command]
pub async fn check_update(app: AppHandle) -> Result<UpdateStatus, String> {
    let update = app.updater().map_err(err)?.check().await.map_err(err)?;
    Ok(UpdateStatus {
        current: app.package_info().version.to_string(),
        available: update.as_ref().map(|u| u.version.clone()),
        notes: update.and_then(|u| u.body),
    })
}

/// Loads the Update, checks the Signature, installs it and restarts
#[tauri::command]
pub async fn install_update(app: AppHandle) -> Result<(), String> {
    let update = app
        .updater()
        .map_err(err)?
        .check()
        .await
        .map_err(err)?
        .ok_or("No Update available")?;

    update
        .download_and_install(|_, _| {}, || {})
        .await
        .map_err(err)?;

    // Don't leave anything secret before update
    app.state::<AppState>().lock_now();
    browser_link::remove_bridge_info();
    app.restart()
}

// === Browser-Connection ===

#[tauri::command]
pub async fn setup_browser() -> Result<(), String> {
    tauri::async_runtime::spawn_blocking(hostsetup::install)
        .await
        .map_err(err)?
}