// SPDX-License-Identifier: LGPL-3.0-or-later
//! Slice-6e-26 tests: DefineButton + BUTTONRECORD.

use std::collections::HashSet;
use std::sync::Arc;

use ffdec_lib::flash::swf_input_stream::SwfInputStream;
use ffdec_lib::flash::tags::define_button_tag::DefineButtonTag;
use ffdec_lib::flash::tags::resolve_tag::{ResolvedTag, resolve_tag};
use ffdec_lib::flash::tags::tag_stub::read_tag_stub;
use ffdec_lib::flash::types::filters::filter::Filter;
use ffdec_lib::flash::types::has_character_id::HasCharacterId;

#[allow(clippy::unwrap_used, reason = "masked header bytes always fit u8")]
fn tag_header_word(id: i32, length_code: i32) -> [u8; 2] {
    let word = (id << 6) | length_code;
    [
        u8::try_from(word & 0xff).unwrap(),
        u8::try_from((word >> 8) & 0xff).unwrap(),
    ]
}

#[allow(clippy::unwrap_used, reason = "test helper builds in-memory tag bytes")]
fn stub_for(id: i32, payload: &[u8]) -> ffdec_lib::flash::tags::tag_stub::TagStub {
    let mut bytes: Vec<u8> = Vec::new();
    bytes.extend_from_slice(&tag_header_word(id, i32::try_from(payload.len()).unwrap()));
    bytes.extend_from_slice(payload);
    let data: Arc<[u8]> = Arc::from(bytes);
    let mut stream = SwfInputStream::new(&data);
    read_tag_stub(&data, &mut stream).unwrap()
}

#[test]
fn define_button_record_with_blend_and_filter() {
    // buttonId 11; record flags 0x3B (blend+
    // filter+hit+over+up), character 21, depth 2,
    // translate matrix, one blur filter, blend 9;
    // end marker 0x00; action bytes 96 05.
    let mut payload: Vec<u8> = vec![0x0b, 0x00, 0x3b, 0x15, 0x00, 0x02, 0x00, 0x0a, 0xae, 0x80];
    payload.push(0x01); // filter count
    payload.push(0x01); // blur id
    payload.extend_from_slice(&[0; 8]); // blurX/blurY
    payload.push(0x08); // passes 1 reserved 0
    payload.push(0x09); // blendMode
    payload.extend_from_slice(&[0x00, 0x96, 0x05]); // end marker + actions
    match resolve_tag(&stub_for(7, &payload)) {
        ResolvedTag::DefineButton(tag) => assert_button_fields(&tag),
        other => panic!("expected DefineButton, got {other:?}"),
    }
}

#[allow(clippy::unwrap_used, reason = "filter list present by construction")]
fn assert_button_fields(tag: &DefineButtonTag) {
    assert_button_core(tag);
    assert_button_tail(tag);
}

fn assert_button_core(tag: &DefineButtonTag) {
    assert_eq!(tag.button_id, 11);
    assert_eq!(tag.get_character_id(), 11);
    assert_eq!(tag.characters.len(), 1);
    let record = &tag.characters[0];
    assert!(record.button_has_blend_mode);
    assert!(record.button_has_filter_list);
    assert!(record.button_state_hit_test);
    assert!(!record.button_state_down);
    assert!(record.button_state_over);
    assert!(record.button_state_up);
    assert_eq!(record.character_id, 21);
    assert_eq!(record.place_depth, 2);
    assert_eq!(record.place_matrix.translate_x, 10);
    assert_eq!(record.place_matrix.translate_y, -3);
}

#[allow(clippy::unwrap_used, reason = "filter list present by construction")]
fn assert_button_tail(tag: &DefineButtonTag) {
    let record = &tag.characters[0];
    assert_eq!(record.blend_mode, 9);
    assert!(record.color_transform.is_none());
    let filters = record.filter_list.clone().unwrap();
    assert_eq!(filters.len(), 1);
    match &filters[0] {
        Some(Filter::Blur(f)) => assert_eq!(f.passes, 1),
        other => panic!("expected Blur filter, got {other:?}"),
    }
    assert_eq!(tag.action_bytes.get_range_data(), vec![0x96, 0x05]);
    let mut needed: HashSet<i32> = HashSet::new();
    tag.get_needed_characters(&mut needed);
    assert_eq!(needed, HashSet::from([21]));
    assert_eq!(
        record.to_string(),
        "BUTTONRECORD (chid: 21, dpt: 2, state: hit over up)"
    );
}

#[test]
fn button_record_copy_is_independent() {
    let mut record = ffdec_lib::flash::types::button_record::ButtonRecord::new();
    record.character_id = 5;
    record.place_matrix.translate_x = 7;
    let mut copied = ffdec_lib::flash::types::button_record::ButtonRecord::copy_from(&record);
    copied.set_character_id(6);
    copied.place_matrix.translate_x = 8;
    assert_eq!(record.character_id, 5);
    assert_eq!(record.place_matrix.translate_x, 7);
    assert_eq!(copied.character_id, 6);
}
