//! Error type for SWF inspection: I/O and SWF/ABC parse failures are
//! values, never panics. The CLI maps every variant to exit code 2.

use std::fmt;
use std::io;

/// Failure to read or parse an SWF/SWC (or one side of a diff).
#[derive(Debug)]
pub enum Error {
    /// File could not be read.
    Io(io::Error),
    /// Bytes are not a parseable SWF (`swf` crate error text).
    Swf(String),
    /// Bytes are not a readable SWC archive (`flex-swc` error text).
    Swc(String),
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Io(e) => write!(f, "I/O error: {e}"),
            Self::Swf(msg) => write!(f, "SWF error: {msg}"),
            Self::Swc(msg) => write!(f, "SWC error: {msg}"),
        }
    }
}

impl std::error::Error for Error {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Io(e) => Some(e),
            Self::Swf(_) | Self::Swc(_) => None,
        }
    }
}

impl From<io::Error> for Error {
    fn from(e: io::Error) -> Self {
        Self::Io(e)
    }
}

impl From<swf::error::Error> for Error {
    fn from(e: swf::error::Error) -> Self {
        Self::Swf(e.to_string())
    }
}
