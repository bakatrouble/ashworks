// SPDX-License-Identifier: LGPL-3.0-or-later
//! Slice-6e-34 tests: DefineFont + DefineFont2.

use std::sync::Arc;

use ffdec_lib::flash::swf_input_stream::SwfInputStream;
use ffdec_lib::flash::tags::resolve_tag::{ResolvedTag, resolve_tag};
use ffdec_lib::flash::tags::tag_stub::read_tag_stub;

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
fn define_font_offset_shapes() {
    // fontId 5, offsets [4, 6], two end-only shapes.
    let payload = [0x05, 0x00, 0x04, 0x00, 0x06, 0x00, 0x11, 0x00, 0x11, 0x00];
    match resolve_tag(&stub_for(10, &payload)) {
        ResolvedTag::DefineFont(tag) => {
            assert_eq!(tag.font_id, 5);
            assert!(!tag.stripped_shapes);
            assert_eq!(tag.glyph_shape_table.len(), 2);
            assert!(tag.glyph_shape_table[0].shape_records[0].is_end());
            assert_eq!(tag.glyph_shape_table[1].num_fill_bits, 1);
        }
        other => panic!("expected DefineFont, got {other:?}"),
    }

    // Empty glyph table (just the id).
    match resolve_tag(&stub_for(10, &[0x07, 0x00])) {
        ResolvedTag::DefineFont(tag) => {
            assert_eq!(tag.font_id, 7);
            assert!(tag.glyph_shape_table.is_empty());
        }
        other => panic!("expected empty DefineFont, got {other:?}"),
    }

    // Zero offset mid-table -> stripped shapes.
    let payload = [0x05, 0x00, 0x04, 0x00, 0x00, 0x00];
    match resolve_tag(&stub_for(10, &payload)) {
        ResolvedTag::DefineFont(tag) => {
            assert!(tag.stripped_shapes);
            assert!(tag.glyph_shape_table.is_empty());
        }
        other => panic!("expected stripped DefineFont, got {other:?}"),
    }
}

#[test]
fn define_font2_layout_and_kerning() {
    // fontId 6, flags 0x83 (layout+italic+bold),
    // lang 1, name "F", 1 glyph: offset 4,
    // code offset 6, shape, code 65, layout block.
    let mut payload: Vec<u8> = vec![
        0x06, 0x00, 0x83, 0x01, 0x01, b'F', 0x01, 0x00, 0x04, 0x00, 0x06, 0x00,
    ];
    payload.extend_from_slice(&[0x11, 0x00]); // glyph shape
    payload.push(65); // code table
    payload.extend_from_slice(&800u16.to_le_bytes()); // ascent
    payload.extend_from_slice(&200u16.to_le_bytes()); // descent
    payload.extend_from_slice(&(-10i16).to_le_bytes()); // leading
    payload.extend_from_slice(&500u16.to_le_bytes()); // advance
    payload.extend_from_slice(&[0x28, 0x45, 0xf1, 0x80]); // bounds rect
    payload.extend_from_slice(&1u16.to_le_bytes()); // kerning count
    payload.extend_from_slice(&[65, 66]);
    payload.extend_from_slice(&(-5i16).to_le_bytes());
    match resolve_tag(&stub_for(48, &payload)) {
        ResolvedTag::DefineFont2(tag) => assert_font2_fields(&tag),
        other => panic!("expected DefineFont2, got {other:?}"),
    }
}

fn assert_font2_fields(tag: &ffdec_lib::flash::tags::define_font2_tag::DefineFont2Tag) {
    assert_font2_core(tag);
    assert_font2_layout(tag);
}

fn assert_font2_core(tag: &ffdec_lib::flash::tags::define_font2_tag::DefineFont2Tag) {
    assert_eq!(tag.font_id, 6);
    assert!(tag.font_flags_has_layout);
    assert!(tag.font_flags_italic);
    assert!(tag.font_flags_bold);
    assert!(!tag.font_flags_wide_codes);
    assert!(!tag.font_flags_wide_offsets);
    assert_eq!(tag.font_name, "F");
    assert!(!tag.stripped_shapes);
    assert_eq!(tag.glyph_shape_table.len(), 1);
    assert_eq!(tag.code_table, vec![65]);
}

fn assert_font2_layout(tag: &ffdec_lib::flash::tags::define_font2_tag::DefineFont2Tag) {
    assert_eq!(tag.font_ascent, 800);
    assert_eq!(tag.font_descent, 200);
    assert_eq!(tag.font_leading, -10);
    assert_eq!(tag.font_advance_table, vec![500]);
    assert_eq!(tag.font_bounds_table.len(), 1);
    assert_eq!(tag.font_bounds_table[0].nbits, 5);
    assert_eq!(tag.font_kerning_table.len(), 1);
    let kerning = &tag.font_kerning_table[0];
    assert_eq!(kerning.font_kerning_code1, 65);
    assert_eq!(kerning.font_kerning_code2, 66);
    assert_eq!(kerning.font_kerning_adjustment, -5);
}
