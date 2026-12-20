//! Config loading / resolution failures.

/// Errors for config loading / resolution.
#[derive(Debug, thiserror::Error)]
pub enum ConfigError {
    #[error("configuration I/O error: {0}")]
    Io(String),
    #[error("configuration parse error: {0}")]
    Xml(String),
    #[error("configuration value error: {0}")]
    Bool(String),
    #[error("configuration value error: {0}")]
    Int(String),
}
