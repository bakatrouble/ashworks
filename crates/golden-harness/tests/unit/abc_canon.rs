//! Synthetic tests for the Tier-A canonical ABC hash.
//!
//! The hex vectors are hand-built minimal DoABC payloads (one method
//! whose body pushes a string, pops/dups, returns). They are shared
//! verbatim with the Python bless twin
//! (`tests/fabricated/gen_shared/abc_canon.py` self-check): if either
//! implementation's encoding drifts, one side's assertion fails against
//! the other's literal expectations.

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    reason = "unit test: fail loudly on bugs"
)]

use golden_harness::abc_canon::{abc_sha256, doabc_sha256};

fn unhex(s: &str) -> Vec<u8> {
    (0..s.len())
        .step_by(2)
        .map(|i| u8::from_str_radix(&s[i..i + 2], 16).expect("hex vector"))
        .collect()
}

/// Pool order `hello, world, m`; body `pushstring hello; pop; returnvoid`.
const BASE: &str = "00000000746573740010002e00000000040568656c6c6f05776f726c64016d02160101020701010101000103000000010000010001010101042c0129470000";
/// Same content, string pool permuted to `world, hello, m` (all indices
/// adjusted): namespace/multiname name, method name, pushstring operand.
const PERM: &str = "00000000746573740010002e000000000405776f726c640568656c6c6f016d02160201020701020101000103000000010000010001010101042c0229470000";
/// Same shape, one string changed (`hello` -> `hallo`).
const CHANGED: &str = "00000000746573740010002e00000000040568616c6c6f05776f726c64016d02160101020701010101000103000000010000010001010101042c0129470000";
/// Same shape, `pop` (0x29) replaced by `dup` (0x2a).
const OPCODE: &str = "00000000746573740010002e00000000040568656c6c6f05776f726c64016d02160101020701010101000103000000010000010001010101042c012a470000";
/// Same shape, body `max_stack` 1 -> 2.
const STACK: &str = "00000000746573740010002e00000000040568656c6c6f05776f726c64016d02160101020701010101000103000000010000010002010101042c0129470000";
/// Duplicate `hello` string-pool entry (multiplicity must count).
const DUP: &str = "00000000746573740010002e00000000050568656c6c6f0568656c6c6f05776f726c64016d02160201020701020101000104000000010000010001010101042c0229470000";

/// Expected base hash, shared with the Python self-check literal.
const BASE_SHA256: &str = "a39efca13a2b17edbc6ce3dcc63512fc998874e9fb392d01e0d4725079e11734";

#[test]
fn permuted_pool_order_hashes_equal() {
    let base = doabc_sha256(&unhex(BASE)).expect("base vector parses");
    let perm = doabc_sha256(&unhex(PERM)).expect("perm vector parses");
    assert_eq!(base, perm, "renumbering must not change the hash");
    assert_eq!(base, BASE_SHA256, "shared-vector drift vs Python twin");
}

#[test]
fn changed_string_hashes_differ() {
    let base = doabc_sha256(&unhex(BASE)).expect("base vector parses");
    let changed = doabc_sha256(&unhex(CHANGED)).expect("changed vector parses");
    assert_ne!(base, changed);
}

#[test]
fn changed_opcode_hashes_differ() {
    let base = doabc_sha256(&unhex(BASE)).expect("base vector parses");
    let opcode = doabc_sha256(&unhex(OPCODE)).expect("opcode vector parses");
    assert_ne!(base, opcode);
}

#[test]
fn duplicate_pool_entry_multiplicity_matters() {
    let base = doabc_sha256(&unhex(BASE)).expect("base vector parses");
    let dup = doabc_sha256(&unhex(DUP)).expect("dup vector parses");
    assert_ne!(base, dup);
}

#[test]
fn max_stack_change_hashes_differ() {
    let base = doabc_sha256(&unhex(BASE)).expect("base vector parses");
    let stack = doabc_sha256(&unhex(STACK)).expect("stack vector parses");
    assert_ne!(base, stack);
}

#[test]
fn minimal_empty_abc_and_error_paths() {
    // minor=16 major=46, every pool/table count 0 (7 pool counts +
    // methods/metadata/instances+classes/scripts/bodies = 12 fields;
    // instances and classes share one count on the wire).
    let mut abc = vec![0x10, 0x00, 0x2e, 0x00];
    abc.resize(4 + 12, 0);
    let h1 = abc_sha256(&abc).expect("empty ABC parses");
    let h2 = abc_sha256(&abc).expect("empty ABC parses again");
    assert_eq!(h1, h2, "hash must be deterministic");
    // Truncated input and an unknown opcode are errors, never panics.
    assert!(abc_sha256(&abc[..5]).is_err());
    let mut bad = unhex(BASE);
    let at = bad
        .windows(3)
        .position(|w| w == [0x2c, 0x01, 0x29])
        .expect("code sequence in base vector");
    bad[at + 2] = 0x00; // undefined opcode where `pop` was
    assert!(doabc_sha256(&bad).is_err());
    // Unterminated DoABC name.
    assert!(doabc_sha256(&[0, 0, 0, 0, b'x']).is_err());
}
