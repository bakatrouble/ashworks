// SPDX-License-Identifier: LGPL-3.0-or-later
//! Slice-6e-35 tests: DefineFont3 + DefineFont4.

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
    if payload.len() < 63 {
        bytes.extend_from_slice(&tag_header_word(id, i32::try_from(payload.len()).unwrap()));
    } else {
        bytes.extend_from_slice(&tag_header_word(id, 0x3f));
        bytes.extend_from_slice(&u32::try_from(payload.len()).unwrap().to_le_bytes());
    }
    bytes.extend_from_slice(payload);
    let data: Arc<[u8]> = Arc::from(bytes);
    let mut stream = SwfInputStream::new(&data);
    read_tag_stub(&data, &mut stream).unwrap()
}

#[test]
fn define_font3_layout_and_kerning() {
    // Same layout as DefineFont2 test (id 75):
    // kerning count read unconditionally.
    let mut payload: Vec<u8> = vec![
        0x06, 0x00, 0x83, 0x01, 0x01, b'F', 0x01, 0x00, 0x04, 0x00, 0x06, 0x00,
    ];
    payload.extend_from_slice(&[0x11, 0x00]);
    payload.push(65);
    payload.extend_from_slice(&800u16.to_le_bytes());
    payload.extend_from_slice(&200u16.to_le_bytes());
    payload.extend_from_slice(&(-10i16).to_le_bytes());
    payload.extend_from_slice(&500u16.to_le_bytes());
    payload.extend_from_slice(&[0x28, 0x45, 0xf1, 0x80]);
    payload.extend_from_slice(&1u16.to_le_bytes());
    payload.extend_from_slice(&[65, 66]);
    payload.extend_from_slice(&(-5i16).to_le_bytes());
    match resolve_tag(&stub_for(75, &payload)) {
        ResolvedTag::DefineFont3(tag) => {
            assert_eq!(tag.font_id, 6);
            assert_eq!(tag.font_name, "F");
            assert_eq!(tag.code_table, vec![65]);
            assert_eq!(tag.font_kerning_table.len(), 1);
            assert_eq!(tag.font_kerning_table[0].font_kerning_adjustment, -5);
            assert_eq!(tag.glyph_shape_table.len(), 1);
        }
        other => panic!("expected DefineFont3, got {other:?}"),
    }
}

#[test]
fn define_font4_raw_font_data() {
    // fontId 6, flags byte 0x05 (hasFontData +
    // bold), name "Embedded", raw font bytes.
    let mut payload: Vec<u8> = vec![0x06, 0x00, 0x05];
    payload.extend_from_slice(b"Embedded\0");
    payload.extend_from_slice(&[0xaa, 0xbb, 0xcc]);
    match resolve_tag(&stub_for(91, &payload)) {
        ResolvedTag::DefineFont4(tag) => {
            assert_eq!(tag.font_id, 6);
            assert_eq!(tag.reserved, 0);
            assert!(tag.font_flags_has_font_data);
            assert!(!tag.font_flags_italic);
            assert!(tag.font_flags_bold);
            assert_eq!(tag.font_name, "Embedded");
            assert_eq!(tag.font_data.get_range_data(), vec![0xaa, 0xbb, 0xcc]);
        }
        other => panic!("expected DefineFont4, got {other:?}"),
    }
}
