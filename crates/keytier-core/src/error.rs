//! Error type shared by every Keytier operation.

use std::fmt;

/// Result alias used across the crate.
pub type Result<T> = std::result::Result<T, Error>;

/// Everything that can go wrong inside the Keytier core.
#[derive(Debug, thiserror::Error)]
pub enum Error {
    /// The input violates a rule (bad bitting, unknown id, bad parameter).
    #[error("{0}")]
    Invalid(String),
    /// A referenced record does not exist.
    #[error("not found: {0}")]
    NotFound(String),
    /// The requested hierarchy does not fit into the lock's combinations.
    #[error("capacity: {0}")]
    Capacity(String),
    /// Encryption, decryption, key derivation or signature failure.
    #[error("crypto: {0}")]
    Crypto(String),
    /// A file or payload is not in the expected format.
    #[error("format: {0}")]
    Format(String),
    /// JSON (de)serialisation failure.
    #[error("json: {0}")]
    Json(#[from] serde_json::Error),
}

impl Error {
    pub(crate) fn invalid(msg: impl fmt::Display) -> Self {
        Error::Invalid(msg.to_string())
    }
    pub(crate) fn not_found(what: impl fmt::Display) -> Self {
        Error::NotFound(what.to_string())
    }
}
