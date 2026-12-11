#![no_main]
//! Fuzz the ASC/ActionScript scanner (libFuzzer sketch, not wired yet).
//!
//! Target API (planned, Phase asc-frontend): `asc_frontend::scan(&str)` must
//! be total over arbitrary bytes: never panic, never hang, bounded memory.
//! Interesting ASC corners (see fuzz/seeds/asc): unterminated block
//! comments/strings, regex-vs-divide ambiguity, generics `>>` splitting,
//! E4X markup inside code.
//!
//! Run (needs nightly + cargo-fuzz, NOT installed on this box):
//!   cargo fuzz run fuzz_asc_scan fuzz/seeds/asc -- -max_len=65536 -dict=fuzz/dict/asc.dict

use libfuzzer_sys::fuzz_target;

fuzz_target!(|data: &[u8]| {
    let text = String::from_utf8_lossy(data);
    // TODO(asc-frontend): replace with the real scanner entry point, e.g.
    //   let _ = asc_frontend::scan(&text);
    let _ = text.len();
});
