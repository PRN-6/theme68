use thiserror::Error;

/// Unified error type shared across theme68 crates and modules.
#[derive(Debug, Error)]
pub enum Theme68Error {
    #[error("I/O error: {0}")]
    Io(#[from] std::io::Error),

    #[error("JSON serialization error: {0}")]
    Json(#[from] serde_json::Error),

    #[error("Configuration error: {0}")]
    Config(String),

    #[error("Security violation: {0}")]
    Security(String),

    #[error("Validation error: {0}")]
    Validation(String),

    #[error("Theme error: {0}")]
    Theme(String),

    #[error("IPC error: {0}")]
    Ipc(String),

    #[error("Windows API error: {0}")]
    Windows(String),

    #[error("Module '{module}' error: {message}")]
    Module { module: String, message: String },

    #[error("Unsupported on this Windows version or hardware: {0}")]
    Unsupported(String),

    #[error("Not found: {0}")]
    NotFound(String),
}

/// Convenience result alias for theme68 operations.
pub type Result<T> = std::result::Result<T, Theme68Error>;
