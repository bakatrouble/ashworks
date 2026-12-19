// SPDX-License-Identifier: LGPL-3.0-or-later
//! Slice-6e-33 tests: DefineEditText.

use std::collections::HashSet;
use std::sync::Arc;

use ffdec_lib::flash::swf_input_stream::SwfInputStream;
use ffdec_lib::flash::tags::define_edit_text_tag::DefineEditTextTag;
use ffdec_lib::flash::tags::resolve_tag::{ResolvedTag, resolve_tag};
use ffdec_lib::flash::tags::tag_stub::read_tag_stub;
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
    bytes.extend_from_slice(&tag_header_word(id, 0x3f));
    bytes.extend_from_slice(&u32::try_from(payload.len()).unwrap().to_le_bytes());
    bytes.extend_from_slice(payload);
    let data: Arc<[u8]> = Arc::from(bytes);
    let mut stream = SwfInputStream::new(&data);
    read_tag_stub(&data, &mut stream).unwrap()
}

#[test]
fn define_edit_text_full_layout() {
    // characterID 12, RECT, flags 0xC7 0x6A
    // (hasText+wordWrap+textColor+maxLength+font+
    // autoSize+layout+border+html), font 9,
    // height 100, color, maxLength 42, layout
    // block, variable + initial text.
    let mut payload: Vec<u8> = vec![0x0c, 0x00, 0x28, 0x45, 0xf1, 0x80, 0xc7, 0x6a, 0x09, 0x00];
    payload.extend_from_slice(&100u16.to_le_bytes());
    payload.extend_from_slice(&[255, 0, 0, 128]);
    payload.extend_from_slice(&42u16.to_le_bytes());
    payload.push(2);
    payload.extend_from_slice(&10u16.to_le_bytes());
    payload.extend_from_slice(&20u16.to_le_bytes());
    payload.extend_from_slice(&5u16.to_le_bytes());
    payload.extend_from_slice(&(-3i16).to_le_bytes());
    payload.extend_from_slice(b"myVar\0");
    payload.extend_from_slice(b"Hello\0");
    match resolve_tag(&stub_for(37, &payload)) {
        ResolvedTag::DefineEditText(tag) => assert_edit_text_fields(&tag),
        other => panic!("expected DefineEditText, got {other:?}"),
    }
}

fn assert_edit_text_fields(tag: &DefineEditTextTag) {
    assert_edit_text_flags(tag);
    assert_edit_text_values(tag);
}

fn assert_edit_text_flags(tag: &DefineEditTextTag) {
    assert_eq!(tag.character_id, 12);
    assert_eq!(tag.bounds.nbits, 5);
    assert!(tag.has_text);
    assert!(tag.word_wrap);
    assert!(!tag.multiline);
    assert!(!tag.password);
    assert!(!tag.read_only);
    assert!(tag.has_text_color);
    assert!(tag.has_max_length);
    assert!(tag.has_font);
    assert!(!tag.has_font_class);
    assert_edit_text_flags2(tag);
}

fn assert_edit_text_flags2(tag: &DefineEditTextTag) {
    assert!(tag.auto_size);
    assert!(tag.has_layout);
    assert!(!tag.no_select);
    assert!(tag.border);
    assert!(!tag.was_static);
    assert!(tag.html);
    assert!(!tag.use_outlines);
}

fn assert_edit_text_values(tag: &DefineEditTextTag) {
    assert_eq!(tag.font_id, 9);
    assert_eq!(tag.font_height, 100);
    assert_eq!(tag.text_color, Some(Rgba::new(255, 0, 0, 128)));
    assert_eq!(tag.max_length, 42);
    assert_eq!(tag.align, DefineEditTextTag::ALIGN_CENTER);
    assert_eq!(tag.left_margin, 10);
    assert_eq!(tag.right_margin, 20);
    assert_eq!(tag.indent, 5);
    assert_eq!(tag.leading, -3);
    assert_eq!(tag.variable_name, "myVar");
    assert_eq!(tag.initial_text.as_deref(), Some("Hello"));
    let mut needed: HashSet<i32> = HashSet::new();
    let mut classes: HashSet<String> = HashSet::new();
    tag.get_needed_characters(&mut needed, &mut classes);
    assert_eq!(needed, HashSet::from([9]));
    assert!(classes.is_empty());
}
