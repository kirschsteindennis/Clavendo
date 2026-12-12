use serde::{Deserialize, Serialize};

/// What the Browser-Extension can ask. There is no more
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum Request {
    /// Is the Vault unlocked?
    Status,
    /// Which Entries match the site? (without passwords)
    Search { url: String },
    /// Accessdata of Entry for this site
    GetCredentials { id: String, url: String },
}

/// Envelope between Host and App: Request plus token
#[derive(Debug, Serialize, Deserialize)]
pub struct Envelope {
    pub token: String,
    pub request: Request,
}

/// Hitlist: right without password
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct Match {
    pub id: String,
    pub title: String,
    pub username: String,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum ErrorCode {
    AppNotRunning,
    Unauthorized,
    Locked,
    NotFound,
    BadRequest,
    Internal,
    /// Browser-Integration is disabled in the Settings
    Disabled,
    /// User needs to Allow Access in App first
    ApprovalRequired,
    /// The User has rejected the Access
    Denied
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum Response {
    Status { locked: bool },
    Matches { entries: Vec<Match> },
    Credentials { username: String, password: String },
    Error { code: ErrorCode, message: String },
}

impl Response {
    pub fn error(code: ErrorCode, message: &str) -> Self {
        Response::Error {
            code,
            message: message.to_owned(),
        }
    }
}

/// Compares two Tokens in constant time, so the time of comparison
/// doesn't tell, how much characters match
pub fn tokens_equal(a: &str, b: &str) -> bool {
    if a.len() != b.len() {
        return false;
    }
    a.bytes().zip(b.bytes()).fold(0u8, |acc, (x, y)| acc | (x ^ y)) == 0
}