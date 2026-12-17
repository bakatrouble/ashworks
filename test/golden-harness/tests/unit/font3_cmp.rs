//! `DEFINEFONT3-ENCODING` guard unit tests: measured Java/port
//! DefineFont3 payload pairs (identical decoded codes/metrics/
//! shapes, different spellings) and structural rejections.

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    reason = "integration test: fail loudly on bugs"
)]

use golden_harness::font3_cmp::{define_font3_sizes_match, live_define_font3_java_len};

/// Stock-writer form measured from a port `mxmlc` embed-font run:
/// name without NUL, 1-bit fill widths, 0-bit empty rects (41 B).
const PORT_FONT3_HEX: &str =
    "01008400064d79466f6e740200060008000a00100010002000a000855571170000cc14cc1400000000";
/// Java form of the same decoded font (44 B).
const JAVA_FONT3_HEX: &str =
    "01008400074d79466f6e74000200060008000a00200020002000a000855571170000cc14cc14080008000000";

fn unhex(s: &str) -> Vec<u8> {
    (0..s.len())
        .step_by(2)
        .map(|i| u8::from_str_radix(&s[i..i + 2], 16).expect("hex vector"))
        .collect()
}

#[test]
fn measured_payloads_share_java_form_length() {
    assert_eq!(live_define_font3_java_len(&unhex(PORT_FONT3_HEX)), Some(44));
    assert_eq!(live_define_font3_java_len(&unhex(JAVA_FONT3_HEX)), Some(44));
}

#[test]
fn structurally_broken_payloads_rejected() {
    let mut payload = unhex(PORT_FONT3_HEX);
    // Truncated tail.
    assert_eq!(live_define_font3_java_len(&payload[..20]), None);
    // Zero glyphs is outside the guard class.
    payload[11] = 0;
    payload[12] = 0;
    assert_eq!(live_define_font3_java_len(&payload), None);
    // Narrow codes: Java forces wide codes for tag 75.
    let mut narrow = unhex(PORT_FONT3_HEX);
    narrow[2] = 0x80;
    assert_eq!(live_define_font3_java_len(&narrow), None);
    // Corrupt first glyph offset breaks span consistency.
    let mut corrupt = unhex(PORT_FONT3_HEX);
    corrupt[13] = 9;
    assert_eq!(live_define_font3_java_len(&corrupt), None);
}

#[test]
fn sizes_match_multiset_form() {
    let tags = vec![(75u16, unhex(PORT_FONT3_HEX))];
    let want = vec![("DefineFontInfo2".to_string(), Some(44))];
    assert!(define_font3_sizes_match(&tags, &want));
    let want45 = vec![("DefineFontInfo2".to_string(), Some(45))];
    assert!(!define_font3_sizes_match(&tags, &want45));
    // A non-font tag does not enter the multiset.
    let no_font = vec![(82u16, unhex(PORT_FONT3_HEX))];
    assert!(!define_font3_sizes_match(&no_font, &want));
}
