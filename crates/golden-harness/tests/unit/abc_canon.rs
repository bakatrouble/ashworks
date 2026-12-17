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

use golden_harness::abc_canon::{abc_sha256, doabc_phaseout_order_shape, doabc_sha256};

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
/// BASE with the first pool string replaced by an absolute debug-path
/// `;;` form (`dir;;App.mxml`, BytecodeEmitter.java:158-162).
const PATH_A: &str = "00000000746573740010002e0000000004122f746d702f6161613b3b4170702e6d786d6c05776f726c64016d02160101020701010101000103000000010000010001010101042c0129470000";
/// Same, longer different directory, same basename.
const PATH_B: &str = "00000000746573740010002e0000000004152f746d702f626262622d783b3b4170702e6d786d6c05776f726c64016d02160101020701010101000103000000010000010001010101042c0129470000";
/// Same directory as PATH_A, different basename.
const PATH_OTHER: &str = "00000000746573740010002e0000000004142f746d702f6161613b3b4f746865722e6d786d6c05776f726c64016d02160101020701010101000103000000010000010001010101042c0129470000";
/// Plain absolute source path string (no `;` reconstruction,
/// `/tmp/aaa/App.mxml`). Under the plain-form mask it normalizes to
/// the same `<WORKDIR>;;App.mxml` token as PATH_A, so its hash equals
/// PATH_A's.
const PLAIN_ABS: &str = "00000000746573740010002e0000000004112f746d702f6161612f4170702e6d786d6c05776f726c64016d02160101020701010101000103000000010000010001010101042c0129470000";
/// `dir;relative;file` reconstruction (BytecodeEmitter.java:171).
const REL_PATH: &str = "00000000746573740010002e0000000004202f746d702f6161613b6d782f636f6e74726f6c733b44617461477269642e617305776f726c64016d02160101020701010101000103000000010000010001010101042c0129470000";
/// Same relative path and basename, different directory.
const REL_PATH_ALT_DIR: &str = "00000000746573740010002e00000000041f2f746d702f7a7a3b6d782f636f6e74726f6c733b44617461477269642e617305776f726c64016d02160101020701010101000103000000010000010001010101042c0129470000";
/// Same directory and relative path as REL_PATH, different basename.
const REL_PATH_OTHER: &str = "00000000746573740010002e00000000041c2f746d702f6161613b6d782f636f6e74726f6c733b4c6973742e617305776f726c64016d02160101020701010101000103000000010000010001010101042c0129470000";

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
fn debug_path_dirs_hash_equal_basenames_stay_sensitive() {
    let hash = |hex: &str| doabc_sha256(&unhex(hex)).expect("vector parses");
    // Only the workdir directory differs: the `;;` reconstruction suffix
    // (basename) is identical, so the canonical hashes must agree.
    assert_eq!(hash(PATH_A), hash(PATH_B), ";; dir must mask");
    assert_eq!(
        hash(REL_PATH),
        hash(REL_PATH_ALT_DIR),
        ";rel;file dir must mask"
    );
    // Negative: same directory, different basename must still diverge.
    assert_ne!(hash(PATH_A), hash(PATH_OTHER), "basename must stay exact");
    assert_ne!(
        hash(REL_PATH),
        hash(REL_PATH_OTHER),
        "relative-form basename must stay exact"
    );
    // Positive: a plain absolutized source path normalizes to the same
    // `<WORKDIR>;;<basename>` token as the flat reconstruction form.
    assert_eq!(hash(PLAIN_ABS), hash(PATH_A), "plain abs path must mask");
}

fn first_hash(s: &str) -> String {
    doabc_sha256(&with_first_string(s)).expect("vector parses")
}

#[test]
fn plain_debug_path_mask_positives() {
    // Plain-form positives (mirrored in the Python self-check):
    // directory masks, basename stays exact.
    assert_eq!(
        first_hash("/tmp/aaa/Widget.as"),
        first_hash("/tmp/bbb-x/Widget.as")
    );
    // Cwd-relative plain form (port FLEX-8 DebugFile) masks like the
    // absolute form.
    assert_eq!(
        first_hash("./pkg/Widget.as"),
        first_hash("/tmp/bbb/Widget.as")
    );
    assert_eq!(first_hash("./Widget.as"), first_hash("/tmp/bbb/Widget.as"));
    assert_eq!(
        first_hash("/tmp/aaa/Widget.AS"),
        first_hash("/tmp/bbb/Widget.AS")
    );
    assert_eq!(
        first_hash(r"C:\work\Widget.as"),
        first_hash("/tmp/bbb/Widget.as")
    );
}

#[test]
fn plain_debug_path_mask_scoping_negatives() {
    // Exact: basename/case/suffix stay exact, a `;rel;`
    // reconstruction keeps its relative segment, and relative or
    // malformed paths never match.
    assert_ne!(
        first_hash("/tmp/aaa/Widget.AS"),
        first_hash("/tmp/aaa/Widget.as")
    );
    assert_ne!(
        first_hash("/tmp/aaa/Widget.as"),
        first_hash("/tmp/aaa/Other.as")
    );
    assert_ne!(
        first_hash("/tmp/aaa;pkg;Widget.as"),
        first_hash("/tmp/aaa/pkg/Widget.as"),
        "relative reconstruction keeps its segment exact"
    );
    assert_ne!(first_hash("./pkg/App.txt"), first_hash("/tmp/bbb/App.txt"));
    assert_ne!(
        first_hash("/tmp/aaa/App.txt"),
        first_hash("/tmp/bbb/App.txt")
    );
    assert_ne!(first_hash("App.mxml"), first_hash("/tmp/aaa/App.mxml"));
    assert_ne!(first_hash("pkg/App.mxml"), first_hash("/tmp/aaa/App.mxml"));
    assert_ne!(first_hash("pkg/App.mxml"), first_hash("other/App.mxml"));
    assert_ne!(first_hash("/App.mxml"), first_hash("/tmp/aaa/App.mxml"));
    assert_ne!(
        first_hash("/tmp/a a/App.mxml"),
        first_hash("/tmp/aaa/App.mxml")
    );
    assert_ne!(
        first_hash("/tmp//aaa/App.mxml"),
        first_hash("/tmp/aaa/App.mxml")
    );
    assert_ne!(
        first_hash("/tmp/aaa/.App.mxml"),
        first_hash("/tmp/aaa/App.mxml")
    );
}

#[test]
fn debug_path_dot_dir_masks_like_absolute_workdir() {
    let hash = |s: &str| doabc_sha256(&with_first_string(s)).expect("vector parses");
    // Port FLEX-8 cwd-relativized DebugFile uses dir segment "."; Java
    // reconstructs an absolute dir (BytecodeEmitter.java:146-174). Same
    // workdir slot => same masked key, suffix stays exact.
    assert_eq!(
        hash(".;com/dir;Helper.as"),
        hash("/tmp/work;com/dir;Helper.as"),
        "dot dir must mask like absolute dir (;rel;file)"
    );
    assert_eq!(
        hash(".;;Helper.as"),
        hash("/tmp/work;;Helper.as"),
        "dot dir must mask like absolute dir (;;file)"
    );
    // Negative: suffix differences still diverge.
    assert_ne!(hash(".;com/dir;Helper.as"), hash(".;com/dir;Other.as"));
    assert_ne!(hash(".;com/dir;Helper.as"), hash(".;other/dir;Helper.as"));
    // Negative: only the literal "." workdir slot is accepted, not other
    // relative dir segments, and a bare "." is not a reconstruction.
    assert_ne!(
        hash("..;com/dir;Helper.as"),
        hash("/tmp/work;com/dir;Helper.as"),
        "\"..\" dir must not mask"
    );
    assert_ne!(
        hash("."),
        hash("/tmp/work;;x.as"),
        "bare dot is not a debug path"
    );
}

/// BASE with its first pool string (`hello`, length-prefixed `\x05`)
/// replaced by `replacement`: the rest of the payload (indices,
/// bodies) is untouched, so only that string's key can move.
fn with_first_string(replacement: &str) -> Vec<u8> {
    let payload = unhex(BASE);
    let at = payload
        .windows(6)
        .position(|w| w == [5, b'h', b'e', b'l', b'l', b'o'])
        .expect("first pool string in base vector");
    let mut out = Vec::new();
    out.extend_from_slice(&payload[..at]);
    out.push(u8::try_from(replacement.len()).expect("test string fits u30 length"));
    out.extend_from_slice(replacement.as_bytes());
    out.extend_from_slice(&payload[at + 6..]);
    out
}

#[test]
fn backing_digit_prefix_hashes_equal_props_stay_sensitive() {
    let hash = |s: &str| doabc_sha256(&with_first_string(s)).expect("vector parses");
    // Positive: only the digit prefix differs (value and length) —
    // the masked property suffix is identical.
    assert_eq!(hash("_97hello"), hash("_3826002220hello"));
    assert_eq!(hash("_0hello"), hash("_2147483648hello"));
    // Positive control: masking must actually engage (a masked
    // backing name hashes differently from the plain property).
    assert_ne!(hash("_97hello"), hash("hello"));
    // Negative: a different property is content, not a hash prefix.
    assert_ne!(hash("_97hello"), hash("_97world"));
    assert_ne!(hash("_97hello"), hash("_97helloo"));
    // Negative: no digit prefix, a leading-zero digit run, and a
    // digits-only string are outside the backing shape and stay
    // exact (each must differ from the masked form).
    assert_ne!(hash("_hello"), hash("_97hello"));
    assert_ne!(hash("_0123hello"), hash("_123hello"));
    assert_ne!(hash("_12345"), hash("_97hello"));
    // Negative: a missing/extra digit run is not hidden — dropping
    // the prefix entirely (above) and changing the suffix length
    // both diverge.
    assert_ne!(hash("_97hello"), hash("_97hell"));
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

#[test]
fn phaseout_order_shape_requires_permutable_runs() {
    // BASE body is `pushstring; pop; returnvoid`: no assignment
    // triples, so the PHASEOUT-ORDER bridge must not engage.
    assert_eq!(doabc_phaseout_order_shape(&unhex(BASE)), None);
    assert_eq!(doabc_phaseout_order_shape(&[0, 0, 0]), None);
    assert_eq!(doabc_phaseout_order_shape(b"not a doabc payload"), None);
}

/// Body `pushstring hello; convert_s; pushstring world;
/// pushstring m; convert_s; pushstring k2; newobject 2; returnvoid`:
/// two string-pair object-literal entries with distinct keys (the
/// generated locale-bundle shape) count as a permutable run.
const LITERAL_RUN: &str = "00000000746573740010002e00010101060568656c6c6f05776f726c64016d026b32027632021601010207010101010001030000000100000100040101010d2c01702c022c03702c045502470000";
/// Same body with the second entry's key repeated (`hello` twice):
/// keys are not distinct, so no run may be counted.
const LITERAL_DUPKEY: &str = "00000000746573740010002e00010101060568656c6c6f05776f726c64016d026b32027632021601010207010101010001030000000100000100040101010d2c01702c022c01702c055502470000";
/// Single literal entry (`newobject 1`): a run needs >= 2 units.
const LITERAL_ONE: &str = "00000000746573740010002e00010101060568656c6c6f05776f726c64016d026b3202763202160101020701010101000103000000010000010004010101082c01702c025501470000";

#[test]
fn phaseout_order_shape_counts_string_pair_literal_runs() {
    assert_eq!(doabc_phaseout_order_shape(&unhex(LITERAL_RUN)), Some(2));
    assert_eq!(doabc_phaseout_order_shape(&unhex(LITERAL_DUPKEY)), None);
    assert_eq!(doabc_phaseout_order_shape(&unhex(LITERAL_ONE)), None);
}
