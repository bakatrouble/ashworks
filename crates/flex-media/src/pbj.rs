//! PBJ shader transcoder: verbatim `DefineBinaryData` passthrough.
//!
//! Ports `flex2.compiler.media.PBJTranscoder` (`application/x-pbj`): the
//! compiler never interprets the PixelBender bytecode — it wraps the file
//! bytes verbatim in a `ByteArray` asset (`className + "ByteArray"`) plus a
//! generated `Shader` subclass. At the tag level that is one
//! `DefineBinaryData` whose payload is byte-identical to the `.pbj` file
//! (verified: all 9 blessed shader payloads equal their `.pbj` sources).
//!
//! Validation here is the 4-byte PixelBender magic (`a5 01 00 00`,
//! little-endian version word) plus a minimum length; anything else is
//! `PbjError`.

/// PixelBender bytecode magic (first 4 bytes of every `.pbj`).
pub const PBJ_MAGIC: [u8; 4] = [0xa5, 0x01, 0x00, 0x00];

/// Failure modes of the PBJ passthrough check.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum PbjError {
    /// Input shorter than the magic + version word.
    #[error("empty PBJ input")]
    Empty,
    /// Magic mismatch (not a PixelBender bytecode file).
    #[error("missing PixelBender magic")]
    NotPbj,
}

/// Validate PBJ bytes for `DefineBinaryData` emission; returns the input
/// slice untouched (verbatim passthrough, like `PBJTranscoder`).
pub fn transcode_pbj(bytes: &[u8]) -> Result<&[u8], PbjError> {
    if bytes.len() < PBJ_MAGIC.len() {
        return Err(PbjError::Empty);
    }
    if bytes[..4] != PBJ_MAGIC {
        return Err(PbjError::NotPbj);
    }
    Ok(bytes)
}
