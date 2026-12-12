//! Semantic diff: equality, volatile canonicalization, first
//! divergence pinpointing, ABC body diffs, malformed inputs.

use swf::Compression;

use swf_inspect::diff::diff_bytes;
use swf_inspect::model::parse_bytes;

use crate::fixture::{BODY0_CODE, Variant, rich_abc, rich_swf};

fn variant_with<F: FnOnce(&mut Variant)>(mutate: F) -> Vec<u8> {
    let mut variant = Variant::default();
    mutate(&mut variant);
    rich_swf(&variant)
}

#[test]
fn identical_is_equal() {
    let bytes = rich_swf(&Variant::default());
    let report = diff_bytes(&bytes, &bytes).unwrap();
    assert!(report.equal);
    assert!(report.first_divergence.is_none());
    assert!(report.header_divergence.is_none());
    assert!(report.masked.is_empty());
    assert!(report.abc_diffs.is_empty());
    assert_eq!(report.abc_units_a, 1);
}

#[test]
fn volatile_fields_canonicalize_equal() {
    let a = rich_swf(&Variant::default());
    let b = variant_with(|v| {
        v.build += 999;
        v.date += 888;
        v.debug_byte = 0xEE;
        // Different-length date text also canonicalizes (element replaced).
        v.metadata = "<xmp><dc:date>Dec 1, 2026</dc:date></xmp>".to_owned();
    });
    let report = diff_bytes(&a, &b).unwrap();
    assert!(
        report.equal,
        "volatile-only differences are masked: {report:?}"
    );
    assert!(report.first_divergence.is_none());
    assert!(
        report.masked.iter().any(|m| m.contains("ProductInfo")),
        "product info masked: {:?}",
        report.masked
    );
    assert!(report.masked.iter().any(|m| m.contains("Metadata")));
    assert!(report.masked.iter().any(|m| m.contains("DebugId")));
}

#[test]
fn compression_and_file_length_are_ignored() {
    let a = rich_swf(&Variant::default());
    let b = variant_with(|v| v.compression = Compression::Zlib);
    let parsed_a = parse_bytes(&a).unwrap();
    let parsed_b = parse_bytes(&b).unwrap();
    assert_ne!(a.len(), b.len());
    assert_eq!(parsed_a.compression, "none");
    assert_eq!(parsed_b.compression, "zlib");
    let report = diff_bytes(&a, &b).unwrap();
    assert!(report.equal, "same movie, different container: {report:?}");
}

#[test]
fn symbol_class_difference_pinpoints_field() {
    let a = rich_swf(&Variant::default());
    let b = variant_with(|v| v.symbol_id = 2);
    let report = diff_bytes(&a, &b).unwrap();
    assert!(!report.equal);
    let div = report.first_divergence.expect("divergence present");
    assert_eq!(div.field, "symbols");
    assert_eq!(div.a, "1=Main");
    assert_eq!(div.b, "2=Main");
    assert_eq!(div.code_a, Some(76));
    assert_eq!(div.name_a, "SymbolClass");
    let parsed = parse_bytes(&a).unwrap();
    let expected = parsed
        .tags
        .iter()
        .find(|t| t.name == "SymbolClass")
        .unwrap()
        .index;
    assert_eq!(div.index, Some(expected));
}

#[test]
fn extra_tag_diverges_at_tag_code() {
    let a = rich_swf(&Variant::default());
    let b = variant_with(|v| v.extra_tag = true);
    let report = diff_bytes(&a, &b).unwrap();
    assert!(!report.equal);
    let div = report.first_divergence.expect("divergence present");
    assert_eq!(div.field, "tag_code");
    // Side a has End (0) where side b has the extra ShowFrame (1).
    assert_eq!(div.code_a, Some(0));
    assert_eq!(div.code_b, Some(1));
}

#[test]
fn header_difference_pinpoints_field() {
    let a = rich_swf(&Variant::default());
    let b = variant_with(|v| v.header_frames = 3);
    let report = diff_bytes(&a, &b).unwrap();
    assert!(!report.equal);
    let div = report.header_divergence.expect("header divergence");
    assert_eq!(div.field, "num_frames");
    assert_eq!(div.a, "1");
    assert_eq!(div.b, "3");
    assert_eq!(div.index, None);
}

#[test]
fn abc_body_first_difference() {
    let a = rich_swf(&Variant::default());
    let changed_code: &[u8] = &[0x29, 0x00, 0x49];
    let b = variant_with(|v| v.abc = rich_abc(changed_code));
    let report = diff_bytes(&a, &b).unwrap();
    assert!(!report.equal);
    assert_eq!(report.abc_diffs.len(), 1);
    let unit = &report.abc_diffs[0];
    assert_eq!(unit.unit, 0);
    assert_eq!(unit.name_a.as_deref(), Some("frame1"));
    let body = unit.first_differing_body.as_ref().expect("body diff");
    assert_eq!(body.index, 0);
    assert_eq!(body.method_a, Some(1));
    assert_eq!(body.name_a.as_deref(), Some("doInit"));
    assert_eq!(body.key, "abc0:body0:method1:doInit");
    assert_eq!(body.offset_in_code, Some(2));
    assert_eq!(body.byte_a, Some(0x47));
    assert_eq!(body.byte_b, Some(0x49));
}

#[test]
fn abc_size_table_rows() {
    let a = rich_swf(&Variant::default());
    let changed_code: &[u8] = &[0x29, 0x00, 0x49];
    let b = variant_with(|v| v.abc = rich_abc(changed_code));
    let report = diff_bytes(&a, &b).unwrap();
    let unit = &report.abc_diffs[0];
    // Size table: body 0 differs, body 1 identical.
    assert_eq!(unit.methods.len(), 2);
    assert!(!unit.methods[0].equal);
    assert!(unit.methods[1].equal);
    assert_eq!(unit.methods[0].code_len_a, Some(3));
    assert_eq!(unit.methods[0].total_len_a, unit.methods[0].total_len_b);
}

#[test]
fn abc_tag_divergence_matches_body_byte() {
    let a = rich_swf(&Variant::default());
    let changed_code: &[u8] = &[0x29, 0x00, 0x49];
    let b = variant_with(|v| v.abc = rich_abc(changed_code));
    let report = diff_bytes(&a, &b).unwrap();
    // Tag-level divergence is the DoAbc2 payload at the same byte.
    let div = report.first_divergence.expect("tag divergence");
    assert_eq!(div.field, "payload");
    assert_eq!(div.code_a, Some(82));
    assert_eq!(div.byte_a, Some(0x47));
    assert_eq!(div.byte_b, Some(0x49));
    let summary = parse_bytes(&a).unwrap().abc_units()[0].1.summary.clone();
    let expected_offset = 11 + summary.bodies[0].code_offset + 2;
    assert_eq!(div.offset, Some(expected_offset));
}

#[test]
fn abc_body_size_difference() {
    let a = rich_swf(&Variant::default());
    let longer: &[u8] = &[0x29, 0x00, 0x47, 0x47];
    let b = variant_with(|v| v.abc = rich_abc(longer));
    let report = diff_bytes(&a, &b).unwrap();
    assert!(!report.equal);
    let unit = &report.abc_diffs[0];
    assert_eq!(unit.methods[0].code_len_a, Some(BODY0_CODE.len()));
    assert_eq!(unit.methods[0].code_len_b, Some(4));
    assert_ne!(
        unit.methods[0].total_len_a, unit.methods[0].total_len_b,
        "size table shows the grown body"
    );
    assert!(unit.methods[1].equal, "second body untouched");
    assert_eq!(
        unit.first_differing_body.as_ref().unwrap().index,
        0,
        "first differing body is body 0"
    );
}

#[test]
fn malformed_inputs_are_errors_not_panics() {
    let good = rich_swf(&Variant::default());
    assert!(diff_bytes(b"not a swf at all", &good).is_err());
    assert!(diff_bytes(&good, b"").is_err());
    let truncated = &good[..good.len() / 3];
    assert!(diff_bytes(truncated, &good).is_err());
    let manual = crate::fixture::manual_swf();
    assert!(diff_bytes(&manual[..manual.len() - 3], &manual).is_err());
    assert!(diff_bytes(&[], &[]).is_err());
    // Bad ABC inside a valid SWF: parseable SWF, ABC error recorded,
    // and the diff still reports the payload difference.
    let bad_abc = variant_with(|v| v.abc = vec![0x10, 0x00]);
    let parsed = parse_bytes(&bad_abc).unwrap();
    let (_, reference) = parsed.abc_units()[0];
    assert!(reference.summary.error.is_some());
    let report = diff_bytes(&bad_abc, &good).unwrap();
    assert!(!report.equal);
    assert!(report.abc_diffs[0].error_a.is_some());
}
