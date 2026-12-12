//! Package/parse failures for the XFL spike.

use thiserror::Error;

/// Errors from opening a package or parsing its XML entries.
#[derive(Debug, Error)]
pub enum XflError {
    #[error("io error: {0}")]
    Io(#[from] std::io::Error),
    #[error("zip error: {0}")]
    Zip(#[from] zip::result::ZipError),
    #[error("missing package entry: {0}")]
    MissingEntry(String),
    #[error("xml error in {entry}: {message}")]
    Xml {
        /// Package entry that failed to parse.
        entry: String,
        /// Underlying parser message.
        message: String,
    },
    #[error("parse error: {0}")]
    Parse(String),
}
