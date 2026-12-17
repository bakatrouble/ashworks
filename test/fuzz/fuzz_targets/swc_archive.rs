#![no_main]
//! Fuzz SWC ZIP archive opening (`flex_swc::SwcArchive::from_reader`)
//! plus catalog parsing on success.
//!
//! Properties: accepted archives respect the entry-count, per-entry and
//! total uncompressed caps; `parse_catalog` completes (typed errors).

use std::io::Cursor;

use flex_swc::archive::{MAX_ENTRIES, MAX_ENTRY_LEN, MAX_TOTAL_LEN};
use flex_swc::SwcArchive;
use libfuzzer_sys::fuzz_target;

fuzz_target!(|data: &[u8]| {
    if data.len() > 65536 {
        return;
    }
    let Ok(archive) = SwcArchive::from_reader(Cursor::new(data), "fuzz.swc".to_string()) else {
        return;
    };
    assert!(archive.entries.len() <= MAX_ENTRIES, "entry count over cap");
    let mut total = 0u64;
    for bytes in archive.entries.values() {
        assert!((bytes.len() as u64) <= MAX_ENTRY_LEN, "entry size over cap");
        total += bytes.len() as u64;
    }
    assert!(total <= MAX_TOTAL_LEN, "total size over cap");
    let _ = archive.parse_catalog();
});
