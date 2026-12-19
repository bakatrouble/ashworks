//! Untrusted-input limits: a header declaring an absurd uncompressed
//! length must be rejected before any inflate allocation.

use flex_swf::limits::{
    MAX_FILE_LENGTH, check_abc_counts, decompress_swf_checked, read_abc_checked,
};
use flex_swf::roundtrip::{RoundTripOptions, roundtrip_bytes};

fn header(signature: [u8; 3], file_length: u32) -> Vec<u8> {
    let mut bytes = signature.to_vec();
    bytes.push(10);
    bytes.extend_from_slice(&file_length.to_le_bytes());
    bytes
}

#[test]
fn huge_declared_length_rejected_before_inflate() {
    // Zip-bomb shape: 8-byte CWS header declaring ~4 GiB, no body at all.
    let bytes = header(*b"CWS", u32::MAX);
    assert!(decompress_swf_checked(&bytes).is_err());
    assert!(roundtrip_bytes(&bytes, &RoundTripOptions::default()).is_err());
}

#[test]
fn declared_length_just_over_cap_rejected() {
    let bytes = header(*b"FWS", MAX_FILE_LENGTH + 1);
    match decompress_swf_checked(&bytes) {
        Ok(_) => panic!("over-cap length must be rejected"),
        Err(err) => assert!(err.to_string().contains("exceeds limit"), "got {err}"),
    }
}

#[test]
fn valid_small_swf_still_roundtrips() {
    use flex_swf::roundtrip::{encode, test_header};
    use swf::Tag;
    let header = test_header(swf::Compression::Zlib);
    let bytes = encode(&header, &[Tag::ShowFrame]).expect("encode");
    let buf = decompress_swf_checked(&bytes).expect("small valid SWF decompresses");
    assert!(!buf.data.is_empty());
    let mem = roundtrip_bytes(&bytes, &RoundTripOptions::default()).expect("roundtrip");
    assert_eq!(mem.reencoded, bytes);
}

fn u30(mut v: u32) -> Vec<u8> {
    let mut out = Vec::new();
    loop {
        let b = (v & 0x7f) as u8;
        v >>= 7;
        if v == 0 {
            out.push(b);
            return out;
        }
        out.push(b | 0x80);
    }
}

#[test]
fn abc_forged_pool_counts_rejected() {
    // Fuzz-found shape (libFuzzer OOM, 2026-12-12): int_count declares
    // ~1e9 entries in a 20-byte file; the AVM2 reader's collect()
    // preallocation aborted instead of erroring.
    let mut forged = vec![16, 0, 46, 0];
    forged.extend(u30(0x3fff_ffff));
    forged.extend_from_slice(&[0; 16]);
    assert!(check_abc_counts(&forged).is_err());
    assert!(read_abc_checked(&forged).is_err());

    // Same shape in the string pool (after four zero counts).
    let mut forged = vec![16, 0, 46, 0];
    for _ in 0..4 {
        forged.extend(u30(0));
    }
    forged.extend(u30(0x3fff_ffff));
    assert!(read_abc_checked(&forged).is_err());
}

#[test]
fn non_swf_corpus_bytes_rejected_flex321() {
    // FLEX-321 corpus container rejects: HTML pages, a gzipped
    // HTML 404, a ZIP archive stub (holds XML), encrypted blobs,
    // and a 1-byte file, all saved as `.swf`. Java FFDec rejects
    // the same representatives (`error.swf.invalid` /
    // `error.swf.headerTooShort`); the Ruffle-backed checked
    // decompress must reject them too -- via the length pre-check
    // or the FWS/CWS/ZWS signature check.
    let html = b"<html><head><title>Loading...</title></head></html>";
    assert!(decompress_swf_checked(html).is_err());
    assert!(decompress_swf_checked(&[0x1f, 0x8b, 0x08, 0, 0, 0, 0, 0, 0, 3]).is_err());
    assert!(decompress_swf_checked(&[0, 0, 0, 0, 0x14, 0, 0, 8, 8, 0]).is_err());
    // Bad signature with a small declared length: reaches the
    // signature check rather than the length pre-check.
    assert!(decompress_swf_checked(&[0x87, 0x8d, 0xbf, 0xd4, 8, 0, 0, 0]).is_err());
    assert!(decompress_swf_checked(b"\n").is_err());
    assert!(decompress_swf_checked(b"").is_err());
}

#[test]
fn abc_empty_and_truncated() {
    // Minimal valid ABC: versions + zero counts everywhere.
    let mut empty = vec![16, 0, 46, 0];
    empty.extend_from_slice(&[0; 12]);
    assert!(read_abc_checked(&empty).is_ok());
    assert!(read_abc_checked(&empty[..6]).is_err());
    assert!(read_abc_checked(&[]).is_err());
}
