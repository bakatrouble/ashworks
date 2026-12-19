// SPDX-License-Identifier: LGPL-3.0-or-later
//! Slice-6e-32 tests: DefineText + DefineText2.

use std::collections::HashSet;
use std::sync::Arc;

use ffdec_lib::flash::swf_input_stream::SwfInputStream;
use ffdec_lib::flash::tags::resolve_tag::{ResolvedTag, resolve_tag};
use ffdec_lib::flash::tags::tag_stub::read_tag_stub;
use ffdec_lib::flash::types::rgb::Rgb;
use ffdec_lib::flash::types::rgba::Rgba;

#[expect(clippy::unwrap_used, reason = "masked header bytes always fit u8")]
fn tag_header_word(id: i32, length_code: i32) -> [u8; 2] {
    let word = (id << 6) | length_code;
    [
        u8::try_from(word & 0xff).unwrap(),
        u8::try_from((word >> 8) & 0xff).unwrap(),
    ]
}

#[expect(clippy::unwrap_used, reason = "test helper builds in-memory tag bytes")]
fn stub_for(id: i32, payload: &[u8]) -> ffdec_lib::flash::tags::tag_stub::TagStub {
    let mut bytes: Vec<u8> = Vec::new();
    bytes.extend_from_slice(&tag_header_word(id, i32::try_from(payload.len()).unwrap()));
    bytes.extend_from_slice(payload);
    let data: Arc<[u8]> = Arc::from(bytes);
    let mut stream = SwfInputStream::new(&data);
    read_tag_stub(&data, &mut stream).unwrap()
}

#[test]
fn define_text_record_rgb() {
    // characterID 12, RECT, translate matrix,
    // glyphBits 5, advanceBits 8; one record
    // (font 9, RGB red, xOffset -5, height 100,
    // glyphs (3,10) (4,-2)); final marker.
    let payload = [
        0x0c, 0x00, 0x28, 0x45, 0xf1, 0x80, 0x0a, 0xae, 0x80, 0x05, 0x08, 0x8d, 0x09, 0x00, 0xff,
        0x00, 0x00, 0xfb, 0xff, 0x64, 0x00, 0x02, 0x18, 0x51, 0x3f, 0x80, 0x00,
    ];
    match resolve_tag(&stub_for(11, &payload)) {
        ResolvedTag::DefineText(tag) => assert_define_text_fields(&tag),
        other => panic!("expected DefineText, got {other:?}"),
    }
}

fn assert_define_text_fields(tag: &ffdec_lib::flash::tags::define_text_tag::DefineTextTag) {
    assert_eq!(tag.character_id, 12);
    assert_eq!(tag.glyph_bits, 5);
    assert_eq!(tag.advance_bits, 8);
    assert_eq!(tag.text_matrix.translate_x, 10);
    assert_eq!(tag.text_records.len(), 1);
    let record = &tag.text_records[0];
    assert!(record.style_flags_has_font);
    assert!(record.style_flags_has_color);
    assert!(record.style_flags_has_x_offset);
    assert!(!record.style_flags_has_y_offset);
    assert_eq!(record.font_id, 9);
    assert_eq!(record.text_color, Some(Rgb::new(255, 0, 0)));
    assert!(record.text_color_a.is_none());
    assert_eq!(record.x_offset, -5);
    assert_eq!(record.text_height, 100);
    assert_glyph_entries(tag, record);
}

fn assert_glyph_entries(
    tag: &ffdec_lib::flash::tags::define_text_tag::DefineTextTag,
    record: &ffdec_lib::flash::types::text_record::TextRecord,
) {
    assert_eq!(record.glyph_entries.len(), 2);
    assert_eq!(record.glyph_entries[0].glyph_index, 3);
    assert_eq!(record.glyph_entries[0].glyph_advance, 10);
    assert_eq!(record.glyph_entries[1].glyph_index, 4);
    assert_eq!(record.glyph_entries[1].glyph_advance, -2);
    let mut needed: HashSet<i32> = HashSet::new();
    tag.get_needed_characters(&mut needed);
    assert_eq!(needed, HashSet::from([9]));
}

#[test]
fn define_text2_record_rgba() {
    // Same layout, RGBA text color (alpha 128).
    let payload = [
        0x0c, 0x00, 0x28, 0x45, 0xf1, 0x80, 0x0a, 0xae, 0x80, 0x05, 0x08, 0x8d, 0x09, 0x00, 0xff,
        0x00, 0x00, 0x80, 0xfb, 0xff, 0x64, 0x00, 0x02, 0x18, 0x51, 0x3f, 0x80, 0x00,
    ];
    match resolve_tag(&stub_for(33, &payload)) {
        ResolvedTag::DefineText2(tag) => {
            assert_eq!(tag.text_records.len(), 1);
            let record = &tag.text_records[0];
            assert_eq!(record.text_color_a, Some(Rgba::new(255, 0, 0, 128)));
            assert!(record.text_color.is_none());
            assert_eq!(record.glyph_entries.len(), 2);
        }
        other => panic!("expected DefineText2, got {other:?}"),
    }
}
