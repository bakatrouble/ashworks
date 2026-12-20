//! Zlib wrapping for SWF tag payloads the Java encoder compressed at write
//! time (`DefineBitsLossless` pixels, `DefineBitsJPEG3` alpha).

/// Zlib-wrap bytes for SWF tag fields the Java encoder compressed at
/// write time (`DefineBitsJPEG3.alphaData` via `markComp()`).
#[must_use]
pub fn zlib_compress(raw: &[u8]) -> Vec<u8> {
    zlib_compress_with(raw, flate2::Compression::default())
}

/// Zlib-wrap `DefineBitsLossless` pixel data at level 9 (`78 DA` header).
/// The Java encoder selects best compression for non-debug SWFs
/// (`flash/swf/TagEncoder.java:175,382,387` and
/// `flash/swf/SwfEncoder.java:128`), so its payloads are the level-9 zlib
/// stream byte for byte; the default level differs only in the header byte.
#[must_use]
pub fn zlib_compress_best(raw: &[u8]) -> Vec<u8> {
    zlib_compress_with(raw, flate2::Compression::best())
}

#[expect(
    clippy::expect_used,
    reason = "flate2 over a Vec sink cannot fail; the invariant is local to this function"
)]
fn zlib_compress_with(raw: &[u8], level: flate2::Compression) -> Vec<u8> {
    use flate2::write::ZlibEncoder;
    use std::io::Write as _;
    let mut enc = ZlibEncoder::new(Vec::new(), level);
    enc.write_all(raw).expect("zlib encode to Vec");
    enc.finish().expect("zlib finish to Vec")
}
