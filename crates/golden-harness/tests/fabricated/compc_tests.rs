//! Synthetic-vector tests for `compc::compare_swc` (extracted
//! from `compc.rs` so both files stay under the layout limit).

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    reason = "integration test: fail loudly on bugs"
)]

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use super::areas::CaseInput;
use super::compc::compare_swc;
use super::link::SizeMode;
use super::tags::TagTable;

// Same synthetic SWF vectors as the unit digest tests: FWS with
// ProductInfo/EnableDebugger2/Metadata/DoABC(PATH_A), and the
// masked digest both twins produce for it.
const SWF_A: &str = "46575309b1000000000c0000005a0a0300000006000000041015cd5b0700000000c71162b3020100000e1075194e4f2d50415353574f52440062133c64633a646174653e323032362d30312d30313c2f64633a646174653e68656c6c6fbf144c00000000000000746573740010002e0000000004122f746d702f6161613b3b4170702e6d786d6c05776f726c64016d02160101020701010101000103000000010000010001010101042c01294700000000";
const DIGEST_A: &str = "bcaa68fe1ca0a683c567dd28df1b9c923b554caf6800fe973c700d1a4f7b14aa";
const PATH_A: &str = "00000000746573740010002e0000000004122f746d702f6161613b3b4170702e6d786d6c05776f726c64016d02160101020701010101000103000000010000010001010101042c0129470000";
const PATH_OTHER: &str = "00000000746573740010002e0000000004142f746d702f6161613b3b4f746865722e6d786d6c05776f726c64016d02160101020701010101000103000000010000010001010101042c0129470000";

fn unhex(s: &str) -> Vec<u8> {
    (0..s.len())
        .step_by(2)
        .map(|i| u8::from_str_radix(&s[i..i + 2], 16).expect("hex vector"))
        .collect()
}

fn find_subslice(hay: &[u8], needle: &[u8]) -> usize {
    hay.windows(needle.len())
        .position(|w| w == needle)
        .expect("subsequence present")
}

fn swap_doabc(swf: &[u8], new_payload: &[u8]) -> Vec<u8> {
    let old_payload = unhex(PATH_A);
    let at = find_subslice(swf, &old_payload);
    let mut out = Vec::with_capacity(swf.len() + new_payload.len());
    out.extend_from_slice(&swf[..at]);
    out.extend_from_slice(new_payload);
    out.extend_from_slice(&swf[at + old_payload.len()..]);
    let delta = i64::try_from(new_payload.len()).expect("len fits i64")
        - i64::try_from(old_payload.len()).expect("len fits i64");
    for field_at in [at - 4, 4] {
        let cur = i64::from(u32::from_le_bytes([
            out[field_at],
            out[field_at + 1],
            out[field_at + 2],
            out[field_at + 3],
        ]));
        let next = u32::try_from(cur + delta).expect("len fits");
        out[field_at..field_at + 4].copy_from_slice(&next.to_le_bytes());
    }
    out
}

fn stage_dir(test_name: &str, library: &[u8]) -> PathBuf {
    let work = std::env::temp_dir().join(format!(
        "golden-swc-mask-{}-{test_name}",
        std::process::id()
    ));
    let out_dir = work.join("out56");
    std::fs::create_dir_all(&out_dir).expect("mkdir");
    std::fs::write(out_dir.join("catalog.xml"), b"0123456789").expect("catalog");
    std::fs::write(out_dir.join("library.swf"), library).expect("library");
    work
}

fn case(masked: BTreeMap<String, String>, library_size: u64) -> CaseInput {
    CaseInput {
        area: "link-swc",
        id: "synthetic-swc-mask".to_string(),
        dir: PathBuf::new(),
        cmd: Vec::new(),
        exit: 0,
        stdout_exp: String::new(),
        stderr_exp: String::new(),
        link_sha: None,
        dump_sha: None,
        tags: Vec::new(),
        swf_abc_sha256: None,
        swf_volatile: false,
        names_only: false,
        table: TagTable::Css,
        swc_entries: vec![
            ("catalog.xml".to_string(), Some(10)),
            ("library.swf".to_string(), Some(library_size)),
        ],
        swc_volatile: false,
        catalog_sha: None,
        swc_masked: masked,
        inject_lr_output: false,
        size_mode: SizeMode::Keep,
        debug_sizes_on_volatile: false,
        catalog_scripts_sorted: false,
    }
}

fn compare(work: &Path, case: &CaseInput) -> Option<(String, String)> {
    let argv = vec!["-output=out56".to_string()];
    compare_swc(case, &argv, work)
}

#[test]
fn masked_field_replaces_size_and_masks() {
    // Live variant: different date/reserved/dc-date bytes only.
    let mut live = unhex(SWF_A);
    let date_at = find_subslice(&live, &1_111_111_111_111u64.to_le_bytes());
    live[date_at..date_at + 8].copy_from_slice(&2_222_222_222_222u64.to_le_bytes());
    let reserved_at = find_subslice(&live, &[0x75, 0x19]);
    live[reserved_at..reserved_at + 2].copy_from_slice(&[0, 0]);
    let work = stage_dir("masked-ok", &live);
    let mut masked = BTreeMap::new();
    masked.insert("library.swf".to_string(), DIGEST_A.to_string());
    // Blessed size deliberately wrong: digest must replace it.
    let case = case(masked, 999);
    assert_eq!(compare(&work, &case), None);
    let _ = std::fs::remove_dir_all(&work);
}

#[test]
fn masked_field_content_mutation_diverges() {
    let live = swap_doabc(&unhex(SWF_A), &unhex(PATH_OTHER));
    let work = stage_dir("masked-bad", &live);
    let mut masked = BTreeMap::new();
    masked.insert("library.swf".to_string(), DIGEST_A.to_string());
    let case = case(masked, 999);
    let out = compare(&work, &case).expect("must diverge");
    assert_eq!(out.0, "swc");
    assert!(out.1.contains("masked digest"), "detail: {}", out.1);
    let _ = std::fs::remove_dir_all(&work);
}

/// Catalog size rule (FLEX-32 genco respell): `catalog.xml`
/// entry size is spelling-dependent (the respelled port
/// catalog is shorter than the Java one), so when a
/// `catalog_sha256` is stored the entry size is not judged;
/// the masked catalog hash below still judges content.
/// Other entries keep size equality.
#[test]
fn catalog_entry_size_ignored_when_sha_stored() {
    let live = unhex(SWF_A);
    let work = stage_dir("catalog-size", &live);
    let mut case = case(BTreeMap::new(), live.len() as u64);
    case.catalog_sha = Some("00".repeat(32));
    case.swc_entries[0].1 = Some(999); // catalog.xml size lies
    // Library size still correct: only the (wrong) stored
    // catalog hash may diverge below, never the size.
    let out = compare(&work, &case).expect("hash must still diverge");
    assert!(out.1.contains("catalog sha"), "detail: {}", out.1);
    let _ = std::fs::remove_dir_all(&work);
}

#[test]
fn absent_masked_field_keeps_size_equality() {
    let live = unhex(SWF_A);
    let work = stage_dir("size-mode", &live);
    let ok = case(BTreeMap::new(), live.len() as u64);
    assert_eq!(compare(&work, &ok), None);
    let bad = case(BTreeMap::new(), 999);
    let out = compare(&work, &bad).expect("size must still diverge");
    assert!(out.1.contains("size"), "detail: {}", out.1);
    let _ = std::fs::remove_dir_all(&work);
}
