use serde::{Deserialize, Serialize};
use std::time::{SystemTime, UNIX_EPOCH};
use uuid::Uuid;

fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Entry {
    pub id: Uuid,
    pub title: String,
    pub username: String,
    pub password: String,
    /// Multiple URLs or App-Names, e.g. "github.com" or "Steam"
    pub urls: Vec<String>,
    pub notes: String,
    pub created_at: u64,
    pub updated_at: u64,
}

impl Entry {
    pub fn new(title: &str, username: &str, password: &str) -> Self {
        let ts = now();
        Self {
            id: Uuid::new_v4(),
            title: title.to_owned(),
            username: username.to_owned(),
            password: password.to_owned(),
            urls: Vec::new(),
            notes: String::new(),
            created_at: ts,
            updated_at: ts
        }
    }

    pub fn touch(&mut self) {
        self.updated_at = now();
    }
}

#[derive(Debug, Default, Serialize, Deserialize)]
pub struct VaultData {
    pub entries: Vec<Entry>,
}