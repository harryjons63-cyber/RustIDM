use storage::StorageError;
use thiserror::Error;

/// Errors produced by the multi-segment download engine.
#[derive(Debug, Error)]
pub enum EngineError {
    #[error("HTTP/Network error: {0}")]
    Network(#[from] reqwest::Error),
    #[error("I/O error: {0}")]
    Io(#[from] std::io::Error),
    #[error("Storage error: {0}")]
    Storage(#[from] StorageError),
    #[error("Unexpected HTTP status {status} for {url}")]
    HttpStatus { status: u16, url: String },
    #[error("Invalid HTTP range response: {0}")]
    InvalidRange(String),
    #[error("Download task join error: {0}")]
    TaskJoin(String),
    #[error("Download cancelled")]
    Cancelled,
}

impl EngineError {
    /// Returns true if the error is likely transient and safe to retry.
    pub fn is_retryable(&self) -> bool {
        match self {
            Self::Network(_) => true,
            Self::HttpStatus { status, .. } => *status >= 500 || *status == 429 || *status == 408,
            Self::Io(err) => matches!(
                err.kind(),
                std::io::ErrorKind::TimedOut
                    | std::io::ErrorKind::Interrupted
                    | std::io::ErrorKind::ConnectionReset
                    | std::io::ErrorKind::ConnectionAborted
                    | std::io::ErrorKind::UnexpectedEof
            ),
            _ => false,
        }
    }
}
