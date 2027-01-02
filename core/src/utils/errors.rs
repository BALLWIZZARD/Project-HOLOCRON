use thiserror::Error;

#[derive(Debug, Error)]
pub enum ProjectHolocronError {
    #[error("Storage error: {0}")]
    Storage(#[from] crate::storage::sqlite::StorageError),

    #[error("Crypto error: {0}")]
    Crypto(#[from] crate::crypto::keys::KeyError),

    #[error("Hashing error: {0}")]
    Hashing(#[from] crate::engines::hashing::HashError),

    #[error("HMAC error: {0}")]
    Hmac(#[from] crate::engines::hmac::HmacError),

    #[error("IO error: {0}")]
    Io(#[from] std::io::Error),

    #[error("Serialization error: {0}")]
    Serialization(#[from] serde_json::Error),

    #[error("Invalid input: {0}")]
    InvalidInput(String),

    #[error("Not found: {0}")]
    NotFound(String),

    #[error("Permission denied: {0}")]
    PermissionDenied(String),

    #[error("Operation cancelled")]
    Cancelled,
}

pub type Result<T> = std::result::Result<T, ProjectHolocronError>;
