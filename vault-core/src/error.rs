use thiserror::Error;

#[derive(Debug, Error)]
pub enum VaultError {
    #[error("Invalid File format: {0}")]
    InvalidFormat(&'static str),

    #[error("Wrong Masterpassword or corrupted file")]
    DecryptionFailed,

    #[error("Cryptographic Failure: {0}")]
    Crypto(String),

    #[error("Invalid Operation: {0}")]
    InvalidOptions(&'static str),

    #[error("Entry not found")]
    NotFound,

    #[error("Serialization Error: {0}")]
    Serde(#[from] serde_json::Error),

    #[error("File Error: {0}")]
    Io(#[from] std::io::Error),
}

pub type Result<T> = std::result::Result<T, VaultError>;