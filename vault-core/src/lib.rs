pub mod crypto;
pub mod error;
pub mod generator;
pub mod model;
pub mod vault;

pub use crypto::KdfParams;
pub use error::{Result, VaultError};
pub use generator::{generate, PasswordOptions};
pub use model::Entry;
pub use vault::Vault;

#[cfg(test)]
mod tests;