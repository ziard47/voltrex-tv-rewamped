use thiserror::Error;

/// Errors produced by channel providers during discovery or metadata sync.
#[derive(Debug, Error)]
pub enum ProviderError {
    #[error("network request failed: {0}")]
    Network(#[from] reqwest::Error),

    #[error("failed to parse provider payload: {0}")]
    Parse(#[from] serde_json::Error),

    #[error("provider returned HTTP {status} for {url}")]
    HttpStatus { status: u16, url: String },

    #[error("country '{0}' was not found by provider")]
    CountryNotFound(String),

    #[error("no playable stream sources available for channel '{0}'")]
    NoPlayableSources(String),
}

/// Errors produced by local SQLite persistence or application directories.
#[derive(Debug, Error)]
pub enum StorageError {
    #[error("database error: {0}")]
    Sqlite(#[from] rusqlite::Error),

    #[error("serialization error: {0}")]
    Json(#[from] serde_json::Error),

    #[error("could not resolve platform application directories")]
    MissingAppDirs,

    #[error("I/O error: {0}")]
    Io(#[from] std::io::Error),
}
