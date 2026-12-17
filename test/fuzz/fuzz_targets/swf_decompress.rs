#![no_main]
//! Fuzz bounded SWF decompression (`flex_swf::limits`) plus the full
//! decompress → parse → re-encode round-trip on success.
//!
//! Property: any accepted image respects `MAX_FILE_LENGTH` (the header
//! pre-check rejects absurd declared lengths before inflating).

use flex_swf::limits::{decompress_swf_checked, MAX_FILE_LENGTH};
use flex_swf::roundtrip::{roundtrip_bytes, RoundTripOptions};
use libfuzzer_sys::fuzz_target;

fuzz_target!(|data: &[u8]| {
    if data.len() > 65536 {
        return;
    }
    if let Ok(buf) = decompress_swf_checked(data) {
        assert!(
            buf.data.len() + 8 <= MAX_FILE_LENGTH as usize,
            "decompressed body over cap"
        );
    }
    let _ = roundtrip_bytes(data, &RoundTripOptions::default());
});
