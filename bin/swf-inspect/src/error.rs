//! Error type for SWF inspection: I/O and SWF/ABC parse failures are
//! values, never panics. The CLI maps every variant to exit code 2.

use std::io;

/// Failure to read or parse an SWF/SWC (or one side of a diff).
#[derive(Debug, thiserror::Error)]
pub enum Error {
    /// File could not be read.
    #[error("I/O error: {0}")]
    Io(#[from] io::Error),
    /// Bytes are not a parseable SWF (`swf` crate error text).
    #[error("SWF error: {0}")]
    Swf(String),
    /// Bytes are not a readable SWC archive (`flex-swc` error text).
    #[error("SWC error: {0}")]
    Swc(String),
}

// Manual (not `#[from]`): the `Swf` field is the error's `String` text,
// so the conversion goes through `to_string()`, not the variant itself.
impl From<swf::error::Error> for Error {
    fn from(e: swf::error::Error) -> Self {
        Self::Swf(e.to_string())
    }
}
