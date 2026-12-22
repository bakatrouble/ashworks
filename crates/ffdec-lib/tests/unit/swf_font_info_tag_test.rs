// SPDX-License-Identifier: LGPL-3.0-or-later
//! DefineFontInfo (id 13).

use std::collections::HashSet;
use std::sync::Arc;

use ffdec_lib::flash::swf_input_stream::SwfInputStream;
use ffdec_lib::flash::tags::base::font_info_tag::FontInfoTag;
use ffdec_lib::flash::tags::define_font_info_tag::DefineFontInfoTag;
use ffdec_lib::flash::tags::resolve_tag::{ResolvedTag, resolve_tag};
use ffdec_lib::flash::tags::tag_stub::TagStub;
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
fn stub_for(id: i32, payload: &[u8]) -> TagStub {
    let mut bytes: Vec<u8> = Vec::new();
    bytes.extend_from_slice(&tag_header_word(id, i32::try_from(payload.len()).unwrap()));
    bytes.extend_from_slice(payload);
    let data: Arc<[u8]> = Arc::from(bytes);
    let mut stream = SwfInputStream::new(&data);
    read_tag_stub(&data, &mut stream).unwrap()
}

#[test]
fn define_font_info_narrow_codes() {
    // fontId 4, netstring "Arial", flags byte
    // 0x16 (shiftJIS+italic+bold), codes UI8.
    let mut payload: Vec<u8> = vec![0x04, 0x00, 0x05];
    payload.extend_from_slice(b"Arial");
    payload.extend_from_slice(&[0x16, 65, 66, 0xe9]);
    match resolve_tag(&stub_for(13, &payload)) {
        ResolvedTag::DefineFontInfo(mut tag) => {
            assert_font_info_fields(&tag);
            tag.add_font_character(1, 300);
            assert!(tag.font_flags_wide_codes);
            assert_eq!(tag.get_code_table(), &vec![65, 300, 66, 0xe9]);
            assert!(tag.tag.is_modified());
        }
        other => panic!("expected DefineFontInfo, got {other:?}"),
    }
}

#[test]
fn define_font_info_wide_codes() {
    // fontId 7, netstring "B", flags byte 0x01
    // (wide codes only), codes UI16.
    let mut payload: Vec<u8> = vec![0x07, 0x00, 0x01, b'B', 0x01];
    payload.extend_from_slice(&0x0100u16.to_le_bytes());
    payload.extend_from_slice(&0x00ffu16.to_le_bytes());
    match resolve_tag(&stub_for(13, &payload)) {
        ResolvedTag::DefineFontInfo(tag) => {
            assert!(tag.font_flags_wide_codes);
            assert_eq!(tag.get_code_table(), &vec![0x0100, 0x00ff]);
            assert_eq!(tag.get_font_name(), "B");
        }
        other => panic!("expected DefineFontInfo, got {other:?}"),
    }
}

fn assert_font_info_fields(tag: &DefineFontInfoTag) {
    assert_eq!(tag.font_id(), 4);
    assert_eq!(tag.get_font_name(), "Arial");
    assert!(tag.is_shift_jis());
    assert!(!tag.is_ansi());
    assert!(tag.get_font_flags_bold());
    assert!(tag.get_font_flags_italic());
    assert!(!tag.font_flags_small_text);
    assert!(!tag.font_flags_wide_codes);
    assert_eq!(tag.get_code_table(), &vec![65, 66, 0xe9]);
    assert_eq!(tag.get_name_properties().get("fid"), Some(&"4".to_string()));
    let mut needed: HashSet<i32> = HashSet::new();
    tag.get_needed_characters(&mut needed);
    assert_eq!(needed, HashSet::from([4]));
}
