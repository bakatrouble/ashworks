//! Bounded SWF decompression for untrusted input.
//!
//! Ruffle's `swf` 0.5 `decompress_swf` caps only the initial
//! `Vec::with_capacity` at 128 MiB, then `read_to_end`s up to the declared
//! `FileLength` — a tiny CWS/ZWS header can declare ~4 GiB and the inflate
//! grows the buffer to it (the LZMA path materializes the whole output
//! the same way). [`decompress_swf_checked`] rejects from the header
//! before any inflate allocation; the post-check re-verifies the body
//! size as defense in depth.

use swf::{decompress_swf, error};

/// Maximum declared uncompressed SWF length (`FileLength`, including the
/// 8-byte signature/version/length header) accepted on untrusted input.
///
/// 64 MiB is far above real-world files (playerglobal `library.swf` is
/// ~0.3 MiB; the largest SDK SWC library images are ~1.3 MiB) with two
/// orders of magnitude of headroom.
pub const MAX_FILE_LENGTH: u32 = 64 * 1024 * 1024;

/// Decompress an SWF held in memory, rejecting headers whose declared
/// uncompressed length exceeds [`MAX_FILE_LENGTH`] before any inflate
/// allocation happens.
pub fn decompress_swf_checked(bytes: &[u8]) -> Result<swf::SwfBuf, error::Error> {
    if bytes.len() >= 8 {
        let declared = u32::from_le_bytes([bytes[4], bytes[5], bytes[6], bytes[7]]);
        if declared > MAX_FILE_LENGTH {
            return Err(error::Error::invalid_data(format!(
                "SWF file length {declared} exceeds limit {MAX_FILE_LENGTH}"
            )));
        }
    }
    let buf = decompress_swf(bytes)?;
    if u64::try_from(buf.data.len()).map_or(true, |n| n + 8 > u64::from(MAX_FILE_LENGTH)) {
        return Err(error::Error::invalid_data(format!(
            "SWF decompressed body {} exceeds limit {MAX_FILE_LENGTH}",
            buf.data.len() + 8
        )));
    }
    Ok(buf)
}
