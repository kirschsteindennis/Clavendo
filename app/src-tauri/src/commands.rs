use std::fs;
use std::path::PathBuf;
use std::sync::{Mutex, MutexGuard};

use serde::{Deserialize, Serialize};
use tauri::State;
use uuid::Uuid;
use vault_core::{generate, Entry, PasswordOptions, Vault};

use crate::state::AppState;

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
    Ok(())
}

#[tauri::command]
pub async fn lock_vault(state: State<'_, AppState>) -> Result<(), String> {
    // The throwing away of the vault overwrites the key in memory (Zeroizing).
    *lock(&state.vault)? = None;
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