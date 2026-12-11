#![no_main]
//! Fuzz the MXML scanner (libFuzzer sketch, not wired yet).
//!
//! Target API (planned, Phase flex-mxml): `flex_mxml::scan(&str)` must be a
//! total function over arbitrary bytes: never panic, never hang, bounded
//! memory. The harness below only exercises what's there today.
//!
//! Run (needs nightly + cargo-fuzz, NOT installed on this box):
//!   cargo fuzz run fuzz_mxml_scan fuzz/seeds/mxml -- -max_len=65536 -dict=fuzz/dict/mxml.dict

use libfuzzer_sys::fuzz_target;

fuzz_target!(|data: &[u8]| {
    let text = String::from_utf8_lossy(data);
    // TODO(flex-mxml): replace with the real scanner entry point, e.g.
    //   let _ = flex_mxml::scan(&text);
    // Until the scanner API lands, assert the only property we own: the
    // lossy conversion itself never panics and is total.
    let _ = text.len();
});
