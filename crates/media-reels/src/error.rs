use storage::StorageError;
use thiserror::Error;

/// Errors returned by the Reels/Media downloader crate.
#[derive(Debug, Error)]
pub enum MediaError {
    #[error("Required binary not found or not executable: {0}")]
    BinaryNotFound(String),
    #[error("I/O error: {0}")]
    Io(#[from] std::io::Error),
    #[error("JSON parse error: {0}")]
    Json(#[from] serde_json::Error),
    #[error("Storage error: {0}")]
    Storage(#[from] StorageError),
    #[error("Process failed (exit code: {code:?}): {stderr}")]
    ProcessFailed { code: Option<i32>, stderr: String },
    #[error("Media download cancelled")]
    Cancelled,
}
