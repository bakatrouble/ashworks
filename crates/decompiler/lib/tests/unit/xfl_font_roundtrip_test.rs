// SPDX-License-Identifier: LGPL-3.0-or-later
//! Synthetic DefineFont3 + static-text round trip:
//! SWF -> XFL (project TTF exported from the tag's own
//! glyph outlines, `fontFile` recorded on the DOMFontItem)
//! -> repo compiler XFL lowering resolves the project font
//! (family absent from the system) and emits embedded
//! font + text tags. Glyph set includes a CJK codepoint.

use std::path::PathBuf;

use ash_driver::adapters::xfl::{lower_document, open_package};
use ffdec_swf::swf::Swf;
use ffdec_xfl::xfl::FlaVersion;
use ffdec_xfl::xfl::XflExportSettings;
use ffdec_xfl::xfl::export::export_package_with;

use super::as3_script_exporter_test::{file_attributes_as3, swf_with_tags, tag_bytes};
use super::embedded_assets_test::rect_bytes;

struct BitWriter {
    bytes: Vec<u8>,
    bits: Vec<u8>,
}

impl BitWriter {
    fn new() -> Self {
        Self {
            bytes: Vec::new(),
            bits: Vec::new(),
        }
    }
    fn ub(&mut self, value: u32, count: usize) {
        for shift in (0..count).rev() {
            self.bits.push(((value >> shift) & 1) as u8);
        }
    }
    fn sb(&mut self, value: i32, count: usize) {
        self.ub(value.cast_unsigned() & ((1u32 << count) - 1), count);
    }
    fn finish(mut self) -> Vec<u8> {
        while !self.bits.len().is_multiple_of(8) {
            self.bits.push(0);
        }
        for chunk in self.bits.chunks(8) {
            let mut byte = 0u8;
            for (i, bit) in chunk.iter().enumerate() {
                if *bit == 1 {
                    byte |= 1 << (7 - i);
                }
            }
            self.bytes.push(byte);
        }
        self.bytes
    }
}

/// Glyph outline in twips (DefineFont3 units): kind 0 empty,
/// kind 1 rectangle 2000x4000, kind 2 quadratic curve.
fn glyph_shape_bytes(kind: u8) -> Vec<u8> {
    let mut w = BitWriter::new();
    w.ub(0, 4); // numFillBits
    w.ub(0, 4); // numLineBits
    if kind > 0 {
        w.ub(0, 1); // StyleChange
        w.ub(0, 4);
        w.ub(1, 1); // moveTo
        w.ub(12, 5); // moveBits=12
        w.sb(0, 12);
        w.sb(0, 12);
    }
    if kind == 1 {
        for (dx, dy, field, bits) in [
            (2000, 0, 10u32, 12usize),
            (0, 4000, 11, 13),
            (-2000, 0, 10, 12),
            (0, -4000, 11, 13),
        ] {
            w.ub(1, 1);
            w.ub(1, 1);
            w.ub(field, 4);
            w.ub(1, 1);
            w.sb(dx, bits);
            w.sb(dy, bits);
        }
    }
    if kind == 2 {
        w.ub(1, 1);
        w.ub(0, 1);
        w.ub(11, 4);
        w.sb(1000, 13);
        w.sb(2000, 13);
        w.sb(1000, 13);
        w.sb(0, 13);
    }
    w.ub(0, 6); // EndShapeRecord
    w.finish()
}

fn define_font3_tag_bytes() -> Vec<u8> {
    let glyphs: Vec<Vec<u8>> = (0..3).map(glyph_shape_bytes).collect();
    let offset_table_len = glyphs.len() * 2 + 2;
    let mut offsets: Vec<u16> = Vec::new();
    let mut acc = u16::try_from(offset_table_len).unwrap();
    for glyph in &glyphs {
        offsets.push(acc);
        acc += u16::try_from(glyph.len()).unwrap();
    }
    let code_table_offset = acc;
    let mut payload = Vec::new();
    payload.extend_from_slice(&7u16.to_le_bytes()); // fontId
    payload.push(0x84); // HasLayout | WideCodes
    payload.push(0); // language code
    payload.push(8); // netstring length
    payload.extend_from_slice(b"TestFont");
    payload.extend_from_slice(&3u16.to_le_bytes()); // numGlyphs
    for offset in &offsets {
        payload.extend_from_slice(&offset.to_le_bytes());
    }
    payload.extend_from_slice(&code_table_offset.to_le_bytes());
    for glyph in &glyphs {
        payload.extend_from_slice(glyph);
    }
    // Codes (u16 in DefineFont3): .notdef, 'A', CJK U+8D85.
    for code in [0u16, 65, 0x8D85] {
        payload.extend_from_slice(&code.to_le_bytes());
    }
    payload.extend_from_slice(&16000u16.to_le_bytes()); // ascent (twips)
    payload.extend_from_slice(&4000u16.to_le_bytes()); // descent
    payload.extend_from_slice(&0i16.to_le_bytes()); // leading
    for advance in [10000u16, 14000, 26000] {
        payload.extend_from_slice(&advance.to_le_bytes());
    }
    payload.extend_from_slice(&rect_bytes(0, 0));
    payload.extend_from_slice(&rect_bytes(2000, 4000));
    payload.extend_from_slice(&rect_bytes(2000, 2000));
    payload.extend_from_slice(&0u16.to_le_bytes()); // kerning count
    tag_bytes(75, &payload)
}

fn define_text_tag_bytes() -> Vec<u8> {
    let mut payload = Vec::new();
    payload.extend_from_slice(&8u16.to_le_bytes()); // character id
    payload.extend_from_slice(&rect_bytes(2000, 2000)); // bounds
    payload.push(0); // identity matrix
    payload.push(2); // glyphBits
    payload.push(16); // advanceBits
    // StyleChangeRecord byte: type0 reserved3 hasFont1 rest0.
    payload.push(0x08);
    payload.extend_from_slice(&7u16.to_le_bytes()); // fontId
    payload.extend_from_slice(&1280u16.to_le_bytes()); // textHeight (twips)
    payload.push(2); // glyphCount
    let mut w = BitWriter::new();
    // GlyphEntry: index UB2, advance SB16.
    w.ub(1, 2);
    w.sb(14000, 16);
    w.ub(2, 2);
    w.sb(26000, 16);
    payload.extend_from_slice(&w.finish());
    payload.push(0); // end record
    tag_bytes(11, &payload)
}

fn place_text_tag_bytes() -> Vec<u8> {
    let mut payload = vec![0x06u8]; // HasMatrix | HasCharacter
    payload.extend_from_slice(&1u16.to_le_bytes()); // depth
    payload.extend_from_slice(&8u16.to_le_bytes()); // character id
    payload.push(0); // identity matrix
    tag_bytes(26, &payload)
}

#[test]
fn define_font3_static_text_round_trips_via_project_font() {
    let swf = swf_with_tags(&[
        file_attributes_as3(),
        define_font3_tag_bytes(),
        define_text_tag_bytes(),
        place_text_tag_bytes(),
        tag_bytes(1, &[]),
    ]);
    let dir: PathBuf =
        std::env::temp_dir().join(format!("ffdec-xfl-font-roundtrip-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let export = export_package_with(
        &swf,
        &dir,
        XflExportSettings::default(),
        FlaVersion::Cs6,
        "FontRoundTrip",
    )
    .expect("XFL export succeeds");

    // The tag's outlines export as a project TTF and the
    // DOMFontItem records the mapping.
    let font_file = export
        .extra_files
        .iter()
        .find(|(p, _)| {
            p.starts_with("LIBRARY/Fonts/")
                && std::path::Path::new(p)
                    .extension()
                    .is_some_and(|ext| ext.eq_ignore_ascii_case("ttf"))
        })
        .map(|(p, _)| p.clone())
        .expect("project font file exported");
    assert!(
        dir.join(&font_file).is_file(),
        "font file written into the package: {font_file}"
    );
    let font_item = export
        .document
        .fonts
        .iter()
        .find(|f| f.raw_attrs.contains_key("fontFile"))
        .expect("DOMFontItem records fontFile");
    assert_eq!(
        font_item.raw_attrs.get("fontFile").map(String::as_str),
        Some(font_file.as_str())
    );
    assert_eq!(
        font_item.raw_attrs.get("font").map(String::as_str),
        Some("TestFont")
    );

    // Recompile: the family is not installed; resolution must
    // come from the project file and emit text as text.
    let (package, document, symbols) = open_package(&dir).expect("package opens");
    let (tags, _classes) = lower_document(
        &document,
        &symbols,
        &package,
        &ash_resolve::abc_emit::EmitOptions::default(),
        None,
    )
    .expect("package lowers through the project font");
    let font_tags: Vec<&swf::Font<'_>> = tags
        .iter()
        .filter_map(|t| match t {
            swf::Tag::DefineFont2(f) => Some(f.as_ref()),
            _ => None,
        })
        .collect();
    assert_eq!(font_tags.len(), 1, "one embedded font emitted");
    assert!(
        font_tags[0].glyphs.len() >= 2,
        "font carries the used glyphs (A + CJK): {:?}",
        font_tags[0].glyphs.len()
    );
    let text_tags = tags
        .iter()
        .filter(|t| matches!(t, swf::Tag::DefineText2(_)))
        .count();
    assert_eq!(text_tags, 1, "static text stays text (DefineText2)");
    let _ = Swf::from_bytes;
}
