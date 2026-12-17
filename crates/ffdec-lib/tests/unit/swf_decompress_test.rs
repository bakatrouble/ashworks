// SPDX-License-Identifier: LGPL-3.0-or-later
//! Slice-6e-11 tests: SWF header bytes, CWS/FWS
//! decompression, deferred LZMA/Harman errors,
//! zlib byte-array helpers.

use std::io::Write as _;

use ffdec_lib::flash::swf::{decompress, get_header_bytes};
use ffdec_lib::flash::swf_compression::SwfCompression;
use ffdec_lib::flash::swf_input_stream::SwfInputStream;

#[allow(
    clippy::expect_used,
    reason = "test helper compresses in-memory bytes; failure is a test failure"
)]
fn zlib_compress(data: &[u8]) -> Vec<u8> {
    let mut encoder = flate2::write::ZlibEncoder::new(Vec::new(), flate2::Compression::default());
    encoder.write_all(data).expect("zlib compress");
    encoder.finish().expect("zlib finish")
}

#[allow(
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
fn decompress_defers_lzma_and_harman() {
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
