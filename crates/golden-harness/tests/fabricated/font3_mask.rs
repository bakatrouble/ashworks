//! `DEFINEFONT3-ENCODING` synthetic tests: a live DefineFont3
//! (tag 75) payload at stock-writer widths (name without NUL,
//! 1-bit shape fill widths, 0-bit empty bounds rects) excuses a
//! stored size equal to its Java-form length (NUL-terminated name,
//! 2-bit fill widths, floored rects); anything else still diverges.
//! Gap: `ls-v-font-embed-00` / `ls-v-mx-font-00` (FLEX-129 chain) —
//! both decoded sides are identical (codes, metrics, shapes); only
//! the three spellings above differ, 41 vs 44 bytes.

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    reason = "integration test: fail loudly on bugs"
)]

use std::path::PathBuf;

use super::areas::CaseInput;
use super::link::SizeMode;
use super::runner::compare_tag_list;
use super::tags::{TagSeq, TagTable, parse_tags};

/// Measured port (stock writer) DefineFont3 payload, 41 bytes:
/// id 1, flags 0x84, name `MyFont` (no NUL), 2 glyphs (codes
/// 32/160, empty outlines), layout ascent 21893 / descent 6001 /
/// leading 0 / advances [5324, 5324], empty bounds, no kernings.
const PORT_FONT3_HEX: &str =
    "01008400064d79466f6e740200060008000a00100010002000a000855571170000cc14cc1400000000";
/// The Java-encoded twin of the same decoded font, 44 bytes:
/// name length 7 incl NUL, 2-bit fill widths, 1-bit-floor rects.
const JAVA_FONT3_HEX: &str =
    "01008400074d79466f6e74000200060008000a00200020002000a000855571170000cc14cc14080008000000";

fn unhex(s: &str) -> Vec<u8> {
    (0..s.len())
        .step_by(2)
        .map(|i| u8::from_str_radix(&s[i..i + 2], 16).expect("hex vector"))
        .collect()
}

fn fws(tags: &[(u16, &[u8])]) -> Vec<u8> {
    let mut body = vec![0x00u8, 0x00, 0x0c, 0x00, 0x00];
    for &(code, payload) in tags {
        let hdr = (code << 6) | 0x3f;
        body.extend_from_slice(&hdr.to_le_bytes());
        body.extend_from_slice(
            &u32::try_from(payload.len())
                .expect("tag fits u32")
                .to_le_bytes(),
        );
        body.extend_from_slice(payload);
    }
    body.extend_from_slice(&0u16.to_le_bytes());
    let mut swf = b"FWS".to_vec();
    swf.push(9);
    swf.extend_from_slice(
        &u32::try_from(body.len())
            .expect("swf fits u32")
            .checked_add(8)
            .expect("swf fits u32")
            .to_le_bytes(),
    );
    swf.extend_from_slice(&body);
    swf
}

fn live(swf: &[u8]) -> Vec<(String, u64)> {
    match parse_tags(swf, TagTable::Css) {
        TagSeq::Tags(tags) => tags,
        TagSeq::Kind(kind) => panic!("expected tags, got kind {kind}"),
    }
}

fn case(tags: Vec<(String, Option<u64>)>) -> CaseInput {
    CaseInput {
        area: "link-swc",
        id: "synthetic-font3-mask".to_string(),
        dir: PathBuf::new(),
        cmd: Vec::new(),
        exit: 0,
        stdout_exp: String::new(),
        stderr_exp: String::new(),
        link_sha: None,
        dump_sha: None,
        tags,
        swf_abc_sha256: None,
        swf_volatile: false,
        names_only: false,
        table: TagTable::Css,
        swc_entries: Vec::new(),
        swc_volatile: false,
        catalog_sha: None,
        swc_masked: std::collections::BTreeMap::new(),
        inject_lr_output: false,
        size_mode: SizeMode::Keep,
        debug_sizes_on_volatile: false,
        catalog_scripts_sorted: false,
    }
}

fn tag(name: &str, size: u64) -> (String, Option<u64>) {
    (name.to_string(), Some(size))
}

#[test]
fn definefont3_stock_widths_excused() {
    let payload = unhex(PORT_FONT3_HEX);
    assert_eq!(payload.len(), 41);
    assert_eq!(unhex(JAVA_FONT3_HEX).len(), 44);
    let swf = fws(&[(75, &payload)]);
    let c = case(vec![tag("DefineFontInfo2", 44), tag("End", 0)]);
    assert!(
        compare_tag_list(&c, &live(&swf), false, Some(&swf)).is_none(),
        "stock-width font at Java-form length must be excused"
    );
}

#[test]
fn definefont3_sorted_run_font_excused() {
    // Sorted Define-run alignment: the font's sorted index differs
    // from its raw index (shape sorts after it), as in
    // ls-v-mx-font-00; the multiset scan must still excuse it.
    let font = unhex(PORT_FONT3_HEX);
    let shape = vec![0x42u8; 10];
    let swf = fws(&[(83, &shape), (75, &font)]);
    let c = case(vec![
        tag("DefineShape4", 10),
        tag("DefineFontInfo2", 44),
        tag("End", 0),
    ]);
    assert!(
        compare_tag_list(&c, &live(&swf), false, Some(&swf)).is_none(),
        "sorted-run font size must be excused"
    );
}

#[test]
fn definefont3_wrong_blessed_size_still_diverges() {
    let payload = unhex(PORT_FONT3_HEX);
    let swf = fws(&[(75, &payload)]);
    let c = case(vec![tag("DefineFontInfo2", 45), tag("End", 0)]);
    let out = compare_tag_list(&c, &live(&swf), false, Some(&swf)).expect("must diverge");
    assert_eq!(out.kind.as_deref(), Some("size"));
}

#[test]
fn definefont3_nonfont_payload_still_diverges() {
    let payload = vec![0u8; 41];
    let swf = fws(&[(75, &payload)]);
    let c = case(vec![tag("DefineFontInfo2", 44), tag("End", 0)]);
    let out = compare_tag_list(&c, &live(&swf), false, Some(&swf)).expect("must diverge");
    assert_eq!(out.kind.as_deref(), Some("size"));
}
