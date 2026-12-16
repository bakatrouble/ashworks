//! Java-faithful SWF emission over the `swf` crate's tag writers:
//! the compression-level selection of `flash/swf/TagEncoder`.
//!
//! `TagEncoder.isDebug()` (`TagEncoder.java:168-171`) reports whether a
//! `DebugEncoder` exists; it is created by the `debugID` handler
//! (`TagEncoder.java:254-262`) when a `DebugID` tag is encoded, which
//! `MovieEncoder` emits exactly when the movie carries a uuid
//! (`MovieEncoder.java:93-96`; `SimpleMovie` sets one iff the linker
//! configuration is debug, `SimpleMovie.java:112-115`).
//! `getCompressionLevel()` (`TagEncoder.java:173-176`) then selects
//! `BestSpeed` for debug movies and `BestCompression` otherwise, and
//! `SwfEncoder.deflate` (`SwfEncoder.java:124-130`) maps those to
//! `Deflater.BEST_SPEED` (1) / `Deflater.BEST_COMPRESSION` (9) — the
//! C zlib stream Java's `Deflater` produces, hence the `zlib` backend
//! here rather than the `swf` fork's miniz `Compression::best()`.

use std::io::Write as _;

use swf::{Compression, Header, Tag, error::Error};

/// `Deflater.BEST_SPEED` (`SwfEncoder.java:127`).
const LEVEL_BEST_SPEED: u32 = 1;
/// `Deflater.BEST_COMPRESSION` (`SwfEncoder.java:127`).
const LEVEL_BEST_COMPRESSION: u32 = 9;

/// Whether `tags` carry a `DebugID`, i.e. Java's `TagEncoder.isDebug()`.
#[must_use]
pub fn is_debug_movie(tags: &[Tag<'_>]) -> bool {
    tags.iter().any(|tag| matches!(tag, Tag::DebugId(_)))
}

/// Emit `plain` (a complete uncompressed `FWS` stream) as `header`
/// prescribes: for `Compression::Zlib`, a `CWS` stream deflated at
/// BestSpeed when `debug`, else BestCompression; other compressions
/// pass through verbatim.
pub fn compress_swf_java(
    header: &Header,
    debug: bool,
    plain: &[u8],
    out: &mut Vec<u8>,
) -> Result<(), Error> {
    if header.compression != Compression::Zlib {
        out.extend_from_slice(plain);
        return Ok(());
    }
    let (Some(signature), Some(length)) = (plain.get(3..4), plain.get(4..8)) else {
        return Err(std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            "plain SWF shorter than its 8-byte header",
        )
        .into());
    };
    out.extend_from_slice(b"CWS");
    out.extend_from_slice(signature);
    out.extend_from_slice(length);
    let level = if debug {
        LEVEL_BEST_SPEED
    } else {
        LEVEL_BEST_COMPRESSION
    };
    let mut encoder = flate2::write::ZlibEncoder::new(&mut *out, flate2::Compression::new(level));
    encoder.write_all(plain.get(8..).unwrap_or_default())?;
    encoder.finish()?;
    Ok(())
}

/// `swf::write_swf` with Java's compression-level selection: the fork
/// writer always deflates at best compression, so zlib movies are
/// written uncompressed and re-deflated here at the level
/// `TagEncoder.getCompressionLevel()` would pick for the tag list.
pub fn write_swf_java(header: &Header, tags: &[Tag<'_>], out: &mut Vec<u8>) -> Result<(), Error> {
    if header.compression != Compression::Zlib {
        return swf::write_swf(header, tags, out);
    }
    let mut plain_header = header.clone();
    plain_header.compression = Compression::None;
    let mut plain = Vec::new();
    swf::write_swf(&plain_header, tags, &mut plain)?;
    compress_swf_java(header, is_debug_movie(tags), &plain, out)
}
