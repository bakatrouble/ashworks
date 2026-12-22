// SPDX-License-Identifier: LGPL-3.0-or-later
//! SWF header bytes, CWS/FWS
//! decompression, garbage LZMA/Harman rejection,
//! zlib byte-array helpers. Also covers ZWS/ABC
//! LZMA fixtures.

use std::io::Write as _;

use ffdec_lib::flash::harman::harman_swf_encrypt::encrypt;
use ffdec_lib::flash::swf::{decompress, get_header_bytes};
use ffdec_lib::flash::swf_compression::SwfCompression;
use ffdec_lib::flash::swf_input_stream::SwfInputStream;

#[expect(
    clippy::expect_used,
    reason = "test helper compresses in-memory bytes; failure is a test failure"
)]
fn zlib_compress(data: &[u8]) -> Vec<u8> {
    let mut encoder = flate2::write::ZlibEncoder::new(Vec::new(), flate2::Compression::default());
    encoder.write_all(data).expect("zlib compress");
    encoder.finish().expect("zlib finish")
}

#[expect(
    clippy::unwrap_used,
    reason = "test helper sizes are tiny; conversion cannot fail in tests"
)]
fn swf_bytes(signature: [u8; 3], version: u8, payload: &[u8]) -> Vec<u8> {
    let mut data: Vec<u8> = Vec::new();
    data.extend_from_slice(&signature);
    data.push(version);
    data.extend_from_slice(&u32::try_from(8 + payload.len()).unwrap().to_le_bytes());
    data.extend_from_slice(payload);
    data
}

#[test]
fn header_bytes_table() {
    assert_eq!(
        get_header_bytes(SwfCompression::None, false, false),
        *b"FWS"
    );
    assert_eq!(
        get_header_bytes(SwfCompression::Zlib, false, false),
        *b"CWS"
    );
    assert_eq!(
        get_header_bytes(SwfCompression::Lzma, false, false),
        *b"ZWS"
    );
    assert_eq!(
        get_header_bytes(SwfCompression::LzmaAbc, false, false),
        *b"ABC"
    );
    assert_eq!(get_header_bytes(SwfCompression::None, true, false), *b"GFX");
    assert_eq!(get_header_bytes(SwfCompression::Zlib, true, false), *b"CFX");
    assert_eq!(get_header_bytes(SwfCompression::None, false, true), *b"fWS");
    // Encrypted lowercase applies only when not GFX.
    assert_eq!(get_header_bytes(SwfCompression::None, true, true), *b"GFX");
    // LZMA_ABC early-returns before the encrypted check.
    assert_eq!(
        get_header_bytes(SwfCompression::LzmaAbc, true, true),
        *b"ABC"
    );
}

#[test]
fn decompress_cws_round_trip() {
    let payload: Vec<u8> = vec![0x28, 0x45, 0xf1, 0x80, 0x43, 0x17, 0x00, 0x00];
    let compressed = zlib_compress(&payload);
    // fileSize declares the uncompressed size: 8 header + 8 payload.
    let mut data: Vec<u8> = Vec::new();
    data.extend_from_slice(b"CWS");
    data.push(11);
    data.extend_from_slice(&16u32.to_le_bytes());
    data.extend_from_slice(&compressed);
    let (header, out) = decompress(&data, false).unwrap();
    assert_eq!(header.compression, SwfCompression::Zlib);
    assert_eq!(header.version, 11);
    assert_eq!(header.file_size, 16);
    assert_eq!(&out[0..3], b"FWS");
    assert_eq!(out[3], 11);
    assert_eq!(&out[8..], payload.as_slice());
}

#[test]
fn decompress_fws_requires_allow_uncompressed() {
    let payload: Vec<u8> = vec![1, 2, 3, 4];
    let data = swf_bytes(*b"FWS", 9, &payload);
    let err = decompress(&data, false).unwrap_err();
    assert_eq!(err.message, "SWF is not compressed");

    let (header, out) = decompress(&data, true).unwrap();
    assert_eq!(header.compression, SwfCompression::None);
    assert_eq!(out, data);
}

#[test]
fn decompress_rejects_garbage_lzma_and_harman() {
    let lzma = swf_bytes(*b"ZWS", 13, &[0u8; 16]);
    assert!(decompress(&lzma, true).is_err());
    let abc = swf_bytes(*b"ABC", 13, &[0u8; 16]);
    assert!(decompress(&abc, true).is_err());
    let harman = swf_bytes(*b"cWS", 13, &[0u8; 16]);
    assert!(decompress(&harman, true).is_err());
    assert!(decompress(b"FWS", true).is_err());
}

#[test]
fn uncompress_byte_array_and_read_bytes_zlib() {
    let original: Vec<u8> = (0u32..300)
        .map(|i| u8::try_from(i & 0xff).unwrap())
        .collect();
    let compressed = zlib_compress(&original);
    let padded: Vec<u8> = [vec![0xff, 0xff], compressed.clone(), vec![0xee]].concat();
    let inflated = SwfInputStream::uncompress_byte_array(&padded, 2, compressed.len()).unwrap();
    assert_eq!(inflated, original);

    let mut stream = SwfInputStream::new(&compressed);
    let read_back = stream
        .read_bytes_zlib(i64::try_from(compressed.len()).unwrap())
        .unwrap();
    assert_eq!(read_back, original);
    assert_eq!(stream.get_pos(), i64::try_from(compressed.len()).unwrap());
}

/// LZMA1-alone raw stream for the repeated body
/// (generated via Python `lzma`, FORMAT_ALONE,
/// lc=3 lp=0 pb=2 dict=1MiB, header stripped).
const ZWS_BYTES: [u8; 46] = [
    0x5a, 0x57, 0x53, 0x0d, 0xa8, 0x00, 0x00, 0x00, 0x26, 0x00, 0x00, 0x00, 0x5d, 0x00, 0x00, 0x10,
    0x00, 0x00, 0x24, 0x19, 0x49, 0x98, 0x6f, 0x10, 0x0f, 0x06, 0x3e, 0xb5, 0x13, 0x0a, 0x48, 0xae,
    0xc3, 0x3f, 0x7c, 0x5f, 0x22, 0xb3, 0xf3, 0x9c, 0xaf, 0xff, 0xfe, 0x72, 0x30, 0x00,
];

const ABC_BYTES: [u8; 50] = [
    0x41, 0x42, 0x43, 0x0d, 0xa8, 0x00, 0x00, 0x00, 0x5d, 0x00, 0x00, 0x10, 0x00, 0xa0, 0x00, 0x00,
    0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x24, 0x19, 0x49, 0x98, 0x6f, 0x10, 0x0f, 0x06, 0x3e, 0xb5,
    0x13, 0x0a, 0x48, 0xae, 0xc3, 0x3f, 0x7c, 0x5f, 0x22, 0xb3, 0xf3, 0x9c, 0xaf, 0xff, 0xfe, 0x72,
    0x30, 0x00,
];

fn lzma_expected() -> Vec<u8> {
    let mut expected: Vec<u8> = Vec::new();
    expected.extend_from_slice(b"FWS");
    expected.push(13);
    expected.extend_from_slice(&168u32.to_le_bytes());
    for _ in 0..10 {
        expected.extend_from_slice(b"Hello LZMA SWF! ");
    }
    expected
}

#[test]
fn decompress_zws_lzma_fixture() {
    let (header, out) = decompress(&ZWS_BYTES, true).unwrap();
    assert_eq!(header.compression, SwfCompression::Lzma);
    assert_eq!(
        header.lzma_properties,
        Some(vec![0x5d, 0x00, 0x00, 0x10, 0x00])
    );
    assert_eq!(out, lzma_expected());
}

#[test]
fn decompress_abc_lzma_fixture() {
    let (header, out) = decompress(&ABC_BYTES, true).unwrap();
    assert_eq!(header.compression, SwfCompression::LzmaAbc);
    assert_eq!(
        header.lzma_properties,
        Some(vec![0x5d, 0x00, 0x00, 0x10, 0x00])
    );
    assert_eq!(out, lzma_expected());
}

/// ZWS stream encoding 1000 `A`s (raw LZMA1 via
/// Python `lzma`, end marker present) but
/// declaring a 900-byte payload: the declared
/// bound cuts inside the encoder's final match,
/// with valid stream bytes past it.
const ZWS_BEYOND_LIMIT_BYTES: [u8; 35] = [
    0x5a, 0x57, 0x53, 0x0d, 0x8c, 0x03, 0x00, 0x00, 0x12, 0x00, 0x00, 0x00, 0x5d, 0x00, 0x00, 0x10,
    0x00, 0x00, 0x20, 0xef, 0xfb, 0xbf, 0xfe, 0xa3, 0xb0, 0xba, 0x6c, 0xaa, 0xf7, 0xff, 0xff, 0x9f,
    0xec, 0x00, 0x00,
];

/// Same LZMA1 stream as `ZWS_BYTES` (160 bytes,
/// end marker present) but declaring a 200-byte
/// payload, so the end marker arrives before
/// the declared bound.
const ZWS_END_MARKER_EARLY_BYTES: [u8; 46] = [
    0x5a, 0x57, 0x53, 0x0d, 0xd0, 0x00, 0x00, 0x00, 0x1d, 0x00, 0x00, 0x00, 0x5d, 0x00, 0x00, 0x10,
    0x00, 0x00, 0x24, 0x19, 0x49, 0x98, 0x6f, 0x10, 0x0f, 0x06, 0x3e, 0xb5, 0x13, 0x0a, 0x48, 0xae,
    0xc3, 0x3f, 0x7c, 0x5f, 0x22, 0xb3, 0xf3, 0x9c, 0xaf, 0xff, 0xfe, 0x72, 0x30, 0x00,
];

// Java `decodeLZMAStream` (SWF.java:3091-3099)
// runs the 7-Zip decoder bounded by `fileSize - 8`
// (`Decoder.java:213` loop guard) and accepts the
// end marker (`Decoder.java:286-310`) at any
// point, so stream bytes past the declared bound
// and an early end marker are both fine; output
// stops at the declared payload size.
#[test]
fn decompress_zws_stream_beyond_declared_limit_truncates() {
    let (header, out) = decompress(&ZWS_BEYOND_LIMIT_BYTES, true).unwrap();
    assert_eq!(header.compression, SwfCompression::Lzma);
    assert_eq!(header.file_size, 908);
    assert_eq!(&out[0..3], b"FWS");
    assert_eq!(out.len(), 908);
    assert!(out[8..].iter().all(|b| *b == b'A'));
}

#[test]
fn decompress_zws_end_marker_before_declared_limit_ok() {
    let (header, out) = decompress(&ZWS_END_MARKER_EARLY_BYTES, true).unwrap();
    assert_eq!(header.compression, SwfCompression::Lzma);
    assert_eq!(header.file_size, 208);
    assert_eq!(&out[8..], &lzma_expected()[8..]);
}

#[test]
fn decompress_harman_zws_round_trip() {
    let encrypted = encrypt(&ZWS_BYTES).unwrap();
    assert_eq!(encrypted[0], b'z');
    let (header, out) = decompress(&encrypted, true).unwrap();
    assert!(header.encrypted);
    assert_eq!(header.compression, SwfCompression::Lzma);
    assert_eq!(out, lzma_expected());
}

/// Builds a CWS file declaring `declared_payload` uncompressed
/// payload bytes over the given (possibly damaged) zlib stream.
#[expect(
    clippy::unwrap_used,
    reason = "test helper sizes are tiny; conversion cannot fail in tests"
)]
fn cws_file(declared_payload: usize, compressed: &[u8]) -> Vec<u8> {
    let mut data: Vec<u8> = Vec::new();
    data.extend_from_slice(b"CWS");
    data.push(11);
    data.extend_from_slice(&u32::try_from(8 + declared_payload).unwrap().to_le_bytes());
    data.extend_from_slice(compressed);
    data
}

// Java `Helper.copyStream(new InflaterInputStream(is), os,
// fileSize - 8)` (SWF.java:3189) reads 4096-byte chunks and
// swallows `IOException` (Helper.java:896-916), so truncated
// or corrupt ZLib tails keep the bytes from successful reads
// instead of failing container decompression.
#[test]
fn decompress_cws_truncated_stream_missing_trailer_keeps_content() {
    let payload: Vec<u8> = (0u32..9000)
        .map(|i| u8::try_from(i % 251).unwrap_or(0))
        .collect();
    let compressed = zlib_compress(&payload);
    // Drop the 4-byte Adler32 trailer: the deflate content is
    // complete but the zlib stream never finishes.
    let truncated = &compressed[..compressed.len() - 4];
    let data = cws_file(payload.len(), truncated);
    let (header, out) = decompress(&data, false).unwrap();
    assert_eq!(header.compression, SwfCompression::Zlib);
    assert_eq!(&out[8..], payload.as_slice());
}

#[test]
fn decompress_cws_truncated_stream_keeps_prefix_only() {
    let payload: Vec<u8> = (0u32..20_000)
        .map(|i| u8::try_from(i % 251).unwrap_or(0))
        .collect();
    let compressed = zlib_compress(&payload);
    let truncated = &compressed[..compressed.len() / 2];
    let data = cws_file(payload.len(), truncated);
    let (_header, out) = decompress(&data, false).unwrap();
    let body = &out[8..];
    assert!(!body.is_empty());
    assert!(body.len() < payload.len());
    assert_eq!(body, &payload[..body.len()]);
}

#[test]
fn decompress_cws_limit_reached_before_corrupt_trailer() {
    let payload: Vec<u8> = (0u32..300)
        .map(|i| u8::try_from(i & 0xff).unwrap_or(0))
        .collect();
    let mut compressed = zlib_compress(&payload);
    // Corrupt the trailer; with a declared limit below the
    // real content size Java stops at the limit and never
    // reads far enough to notice.
    let last = compressed.len() - 1;
    compressed[last] ^= 0xff;
    let data = cws_file(100, &compressed);
    let (_header, out) = decompress(&data, false).unwrap();
    assert_eq!(&out[8..], &payload[..100]);
}

// the 83 Games-corpus container rejects are not SWF
// bytes at all -- HTML error/redirect pages saved as `.swf`, a
// gzipped HTML 404, ZIP archives holding XML, one 1-byte file,
// and encrypted Pocoyo assets (no SWF signature anywhere, no
// single-byte XOR to one). Java `SWF.decodeHeader`
// (SWF.java:3108-3112) throws `error.swf.invalid` for any
// signature outside `swfSignatures` (SWF.java:669-679), and
// `SWF.decompress` throws `error.swf.headerTooShort` under
// 8 bytes (SWF.java:3158-3160); Java FFDec v26.6.0 `-header`
// rejects every representative identically.
#[test]
fn decompress_rejects_non_swf_corpus_bytes() {
    let cases: [&[u8]; 5] = [
        b"<html><head><title>Loading...</title></head><body>redirect</body></html>",
        b"<!DOCTYPE html>\r\n<html lang=\"en\"><head></head></html>",
        &[0x1f, 0x8b, 0x08, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x03],
        &[0x00, 0x00, 0x00, 0x00, 0x14, 0x00, 0x00, 0x08, 0x08, 0x00],
        &[0x87, 0x8d, 0xbf, 0xd4, 0x30, 0xef, 0xc9, 0xab],
    ];
    for case in cases {
        let err = decompress(case, true).unwrap_err();
        assert_eq!(err.message, "error.swf.invalid");
    }
    let tinies: [&[u8]; 3] = [b"\n", b"", b"FWS"];
    for tiny in tinies {
        let err = decompress(tiny, true).unwrap_err();
        assert_eq!(err.message, "error.swf.headerTooShort");
    }
}

#[test]
fn decompress_cws_garbage_zlib_header_yields_empty_body() {
    // Java: the first InflaterInputStream read throws and
    // copyStream ignores it, leaving an empty body.
    let data = cws_file(16, &[0xffu8; 16]);
    let (header, out) = decompress(&data, false).unwrap();
    assert_eq!(header.compression, SwfCompression::Zlib);
    assert_eq!(out.len(), 8);
    assert_eq!(&out[0..3], b"FWS");
}
