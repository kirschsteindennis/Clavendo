use std::fs;
use std::path::PathBuf;
use std::sync::{Mutex, MutexGuard};

use serde::{Deserialize, Serialize};
use tauri::State;
use uuid::Uuid;
use vault_core::{generate, Entry, PasswordOptions, Vault};

use crate::state::AppState;

const LOCKED: &str = "The Vault is locked";
const MIN_MASTER_LEN: usize = 12;

// === Helper Functions ===

fn err<E: std::fmt::Display>(e: E) -> String {
    e.to_string()
}

fn lock<T>(m: &Mutex<T>) -> Result<MutexGuard<'_, T>, String> {
    m.lock().map_err(|_| "Internal Error".to_string())
}

fn vault_path(state: &AppState) -> Result<PathBuf, String> {
    let settings = lock(&state.settings)?;
    let path = settings.effective_vault_path().map_err(err);
    path
}

fn parse_id(s: &str) -> Result<Uuid, String> {
    Uuid::parse_str(s).map_err(|_| "Invalid Entry-ID".to_string())
}

// === Data Types for Communication with UI ===

