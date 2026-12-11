//! Untrusted-input limits: a header declaring an absurd uncompressed
//! length must be rejected before any inflate allocation.

use flex_swf::limits::{decompress_swf_checked, MAX_FILE_LENGTH};
use flex_swf::roundtrip::{roundtrip_bytes, RoundTripOptions};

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
