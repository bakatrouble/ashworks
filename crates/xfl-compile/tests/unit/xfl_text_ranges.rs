//! Point-list `embedRanges` pins (see `xfl_text_named`
//! for the span-form ranges): indices 7/9 expand from the
//! generated merged-span tables and intersect the resolved
//! family; zero-coverage ranges gate; 9999 = all ranges.

use super::xfl_text_named::{attrs, library_doc, sans_family};

fn cjk_family(family: &str) -> Option<String> {
    flex_media::find_system_font(family, false, false)
        .is_some()
        .then(|| family.to_string())
}

fn embedded_codes(doc: &flex_xfl::DomDocument) -> Vec<u16> {
    let mut lowerer = flex_xfl_compile::Lowerer::new(&[]);
    let tags = lowerer.document_tags(doc).expect("library dynamic lowers");
    let font = tags
        .iter()
        .find_map(|t| match t {
            swf::Tag::DefineFont2(font) => Some(font.as_ref()),
            _ => None,
        })
        .expect("embedded font tag");
    font.glyphs.iter().map(|g| g.code).collect()
}

#[test]
fn point_list_kanji_range_embeds_intersected_glyphs() {
    // Index 7 (Japanese Kanji Level 1, point list): with
    // Noto Sans CJK JP the tag carries the table glyphs the
    // family provides (3172 of 3173; U+2252 absent) plus
    // the always-space = 3173 glyphs, first/last/sample
    // codepoints pinned.
    let Some(family) = cjk_family("Noto Sans CJK JP") else {
        eprintln!("skip: no Noto Sans CJK JP on this box");
        return;
    };
    let doc = library_doc(
        "MyLibFont",
        "x",
        attrs(&[("font", &family), ("embedRanges", "7")]),
    );
    let codes = embedded_codes(&doc);
    assert_eq!(codes.len(), 3173, "3172 table glyphs + always-space");
    let set: std::collections::BTreeSet<u16> = codes.iter().copied().collect();
    for cp in [0x0020u16, 0x00A7, 0x2019, 0x30FB, 0x4E00, 0xFFE3] {
        assert!(set.contains(&cp), "U+{cp:04X} embedded");
    }
    assert!(!set.contains(&0x2252), "U+2252 absent from family");
}

#[test]
fn point_list_hangul_range_embeds_intersected_glyphs() {
    // Index 9 (Basic Hangul, point list incl. U+0000):
    // range glyphs intersect the family (3276 found; the
    // table's control points have no glyphs), space is in
    // the found set so no extra always-space glyph.
    let Some(family) = cjk_family("Noto Sans CJK KR") else {
        eprintln!("skip: no Noto Sans CJK KR on this box");
        return;
    };
    let doc = library_doc(
        "MyLibFont",
        "x",
        attrs(&[("font", &family), ("embedRanges", "9")]),
    );
    let codes = embedded_codes(&doc);
    assert_eq!(codes.len(), 3276);
    let set: std::collections::BTreeSet<u16> = codes.iter().copied().collect();
    for cp in [0x0020u16, 0x0041, 0x3131, 0xAC00, 0xFFE6] {
        assert!(set.contains(&cp), "U+{cp:04X} embedded");
    }
    assert!(!set.contains(&0x0000), "U+0000 has no glyph");
}

#[test]
fn range_with_zero_family_coverage_gates() {
    // A range contributing zero glyphs from the resolved
    // family cannot lower as authored: Devanagari (16)
    // against a Latin sans gates before emission.
    let Some(family) = sans_family() else {
        eprintln!("skip: no sans system font on this box");
        return;
    };
    let doc = library_doc(
        "MyLibFont",
        "x",
        attrs(&[("font", &family), ("embedRanges", "16")]),
    );
    let mut lowerer = flex_xfl_compile::Lowerer::new(&[]);
    assert!(lowerer.document_tags(&doc).is_none());
    assert!(lowerer.defs().is_empty());
}

#[test]
fn embed_ranges_9999_embeds_all_ranges_union() {
    // 9999 = all ranges (JSFL "all"; FFDec writes it when
    // the font covers every range): union of indices
    // 1..=25 intersected with the resolved DejaVu Sans
    // face (resolver tie-break picks ExtraLight first on
    // this box: 1476 of the union's 39476 codepoints; the
    // regular face carries 2479 — pin the floor + samples).
    if flex_media::find_system_font("DejaVu Sans", false, false).is_none() {
        eprintln!("skip: DejaVu Sans absent on this box");
        return;
    }
    let doc = library_doc(
        "MyLibFont",
        "x",
        attrs(&[("font", "DejaVu Sans"), ("embedRanges", "9999")]),
    );
    let codes = embedded_codes(&doc);
    assert!(
        codes.len() >= 1476,
        "union intersected with resolved face: {} glyphs",
        codes.len()
    );
    let set: std::collections::BTreeSet<u16> = codes.iter().copied().collect();
    for cp in [0x0020u16, 0x0041, 0x0061, 0x0035, 0x00E9, 0x03B1, 0x0410] {
        assert!(set.contains(&cp), "U+{cp:04X} embedded");
    }
}
