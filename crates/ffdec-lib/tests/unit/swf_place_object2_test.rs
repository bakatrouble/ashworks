// SPDX-License-Identifier: LGPL-3.0-or-later
//! PlaceObject2,
//! DefineTextFormat, RGBA/text-format records.

use std::collections::HashSet;
use std::sync::Arc;

use ffdec_lib::flash::swf_input_stream::SwfInputStream;
use ffdec_lib::flash::tags::base::place_object_type_tag::PlaceObjectTypeTag;
use ffdec_lib::flash::tags::place_object2_tag::PlaceObject2Tag;
use ffdec_lib::flash::tags::resolve_tag::{ResolvedTag, resolve_tag};
use ffdec_lib::flash::tags::tag_stub::TagStub;
use ffdec_lib::flash::tags::tag_stub::read_tag_stub;
use ffdec_lib::flash::types::has_character_id::HasCharacterId;
use ffdec_lib::flash::types::rgb::Rgb;
use ffdec_lib::flash::types::rgba::Rgba;
use ffdec_lib::flash::types::text::format::text_format_record::TextFormatRecord;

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
fn place_object2_flagged_fields() {
    // flags 0x67: clipDepth+name+matrix+character
    // +move; depth 7, character 9, translate-only
    // MATRIX (0A AE 80), name "hero", clipDepth 4.
    let mut payload: Vec<u8> = vec![0x67, 0x07, 0x00, 0x09, 0x00, 0x0a, 0xae, 0x80];
    payload.extend_from_slice(b"hero\0");
    payload.extend_from_slice(&[0x04, 0x00]);
    match resolve_tag(&stub_for(26, &payload)) {
        ResolvedTag::PlaceObject2(mut tag) => {
            assert_po2_fields(&tag);
            tag.set_character_id(-1);
            assert!(!tag.place_flag_has_character);
            assert_eq!(tag.get_character_id(), -1);
        }
        other => panic!("expected PlaceObject2, got {other:?}"),
    }
}

fn assert_po2_fields(tag: &PlaceObject2Tag) {
    assert_po2_flags(tag);
    assert_po2_values(tag);
}

fn assert_po2_flags(tag: &PlaceObject2Tag) {
    assert!(tag.place_flag_has_clip_depth);
    assert!(tag.place_flag_has_name);
    assert!(!tag.place_flag_has_ratio);
    assert!(tag.place_flag_has_matrix);
    assert!(tag.place_flag_has_character);
    assert!(tag.place_flag_move);
    assert!(!tag.place_flag_has_clip_actions);
}

#[expect(clippy::unwrap_used, reason = "matrix present by construction")]
fn assert_po2_values(tag: &PlaceObject2Tag) {
    assert_eq!(tag.depth, 7);
    assert_eq!(tag.character_id, 9);
    assert_eq!(tag.get_character_id(), 9);
    let matrix = tag.get_matrix().unwrap();
    assert_eq!(matrix.translate_x, 10);
    assert_eq!(matrix.translate_y, -3);
    assert_eq!(tag.get_instance_name(), Some("hero"));
    assert_eq!(tag.get_clip_depth(), 4);
    assert_eq!(tag.get_ratio(), -1);
    assert!(tag.flag_move());
    assert_eq!(tag.get_place_object_num(), 2);
    assert_eq!(
        tag.get_name_properties().get("nm"),
        Some(&"\"hero\"".to_string())
    );
    let mut needed: HashSet<i32> = HashSet::new();
    tag.get_needed_characters(&mut needed);
    assert_eq!(needed, HashSet::from([9]));
}

#[test]
fn place_object2_clip_actions_raw_records() {
    // flags 0x82: clipActions+character; depth 2,
    // character 9, reserved 0, keyUp flag only,
    // raw records AA BB.
    let payload = [
        0x82, 0x02, 0x00, 0x09, 0x00, 0x00, 0x00, 0x80, 0x00, 0xaa, 0xbb,
    ];
    match resolve_tag(&stub_for(26, &payload)) {
        ResolvedTag::PlaceObject2(tag) => {
            assert!(tag.place_flag_has_clip_actions);
            assert!(tag.matrix.is_none());
            assert!(tag.get_matrix().is_none());
            let actions = tag.clip_actions.clone().unwrap();
            assert_eq!(actions.reserved, 0);
            assert!(actions.all_event_flags.clip_event_key_up);
            assert!(!actions.all_event_flags.clip_event_data);
            assert_eq!(actions.records_data.get_range_data(), vec![0xaa, 0xbb]);
        }
        other => panic!("expected PlaceObject2, got {other:?}"),
    }
}

#[test]
fn define_text_format_records() {
    // textId 6, RECT (nbits 5, xmin 1), records:
    // FONT_ID 12, text "Hi", COLOR rgba, end.
    let mut payload: Vec<u8> = vec![0x06, 0x00, 0x28, 0x45, 0xf1, 0x80];
    payload.extend_from_slice(&[
        0x81, 0x0c, 0x00, // control type 1 (font id), UI16 12
        0x02, 0x48, 0x00, 0x69, 0x00, // text length 2, "Hi" pairs
        0x83, 0xff, 0x00, 0x80, 0x40, // control type 3 (color), RGBA
        0x00, // end record
    ]);
    match resolve_tag(&stub_for(42, &payload)) {
        ResolvedTag::DefineTextFormat(tag) => {
            assert_eq!(tag.text_id, 6);
            assert_eq!(tag.bounds.nbits, 5);
            assert_eq!(tag.records.len(), 3);
            assert_record_kinds(&tag.records);
            assert_eq!(tag.get_character_id(), 6);
        }
        other => panic!("expected DefineTextFormat, got {other:?}"),
    }
}

fn assert_record_kinds(records: &[TextFormatRecord]) {
    match &records[0] {
        TextFormatRecord::Control(control) => {
            assert_eq!(control.record_type, 1);
            assert_eq!(control.font_id, 12);
            assert_eq!(control.get_format_record_id(), 0x81);
        }
        other => panic!("expected font-id control, got {other:?}"),
    }
    match &records[1] {
        TextFormatRecord::Text(text) => {
            assert_eq!(text.text, "Hi");
            assert_eq!(text.get_format_record_id(), 2);
        }
        other => panic!("expected text record, got {other:?}"),
    }
    match &records[2] {
        TextFormatRecord::Control(control) => {
            assert_eq!(control.record_type, 3);
            assert_eq!(control.color, Rgba::new(255, 0, 128, 64));
            assert_eq!(control.color.to_hex_argb(), "#40ff0080");
        }
        other => panic!("expected color control, got {other:?}"),
    }
}

#[test]
fn rgba_basics() {
    let color = Rgba::from_argb_int(0x0102_0304);
    assert_eq!(color, Rgba::new(2, 3, 4, 1));
    assert_eq!(color.to_int(), 0x0102_0304);
    assert_eq!(color.to_string(), "[RGB red:2, green:3, blue:4, alpha:1]");
    let from_rgb = Rgba::from_rgb(&Rgb::new(9, 8, 7));
    assert_eq!(from_rgb.alpha, 255);
    assert_eq!(from_rgb.to_hex_argb(), "#ff090807");
}
