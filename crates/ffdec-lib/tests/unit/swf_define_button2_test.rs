// SPDX-License-Identifier: LGPL-3.0-or-later
//! Slice-6e-27 tests: DefineButton2 + BUTTONCONDACTION.

use std::collections::HashSet;
use std::sync::Arc;

use ffdec_lib::flash::swf_input_stream::SwfInputStream;
use ffdec_lib::flash::tags::define_button2_tag::DefineButton2Tag;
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
fn define_button2_record_and_cond_actions() {
    // buttonId 11, reserved 0 + trackAsMenu 1,
    // actionOffset 9 (>0); one up-record (char 21,
    // depth 2, translate matrix, CWTA CF A0 4E 60);
    // end marker; cond-action size 6 (idleToOverDown
    // + idleToOverUp, keyPress 65, overDownToIdle,
    // 2 action bytes); last cond-action size 0.
    let payload = [
        0x0b, 0x00, 0x01, 0x09, 0x00, 0x01, 0x15, 0x00, 0x02, 0x00, 0x0a, 0xae, 0x80, 0xcf, 0xa0,
        0x4e, 0x60, 0x00, 0x06, 0x00, 0x81, 0x83, 0x96, 0x1d, 0x00, 0x00, 0x00, 0x00, 0x00,
    ];
    match resolve_tag(&stub_for(34, &payload)) {
        ResolvedTag::DefineButton2(tag) => assert_button2_fields(&tag),
        other => panic!("expected DefineButton2, got {other:?}"),
    }
}

#[expect(
    clippy::unwrap_used,
    reason = "records/actions present by construction"
)]
fn assert_button2_fields(tag: &DefineButton2Tag) {
    assert_eq!(tag.button_id, 11);
    assert!(tag.track_as_menu);
    assert_eq!(tag.reserved, 0);
    assert_eq!(tag.characters.len(), 1);
    let record = &tag.characters[0];
    assert!(record.button_state_up);
    assert_eq!(record.character_id, 21);
    let cx = record.color_transform.clone().unwrap();
    assert_eq!(cx.red_mult_term, -1);
    assert_eq!(cx.alpha_mult_term, 1);
    assert_eq!(cx.green_add_term, -2);
    assert_eq!(cx.alpha_add_term, 0);

    assert_button2_actions(tag);
}

fn assert_button2_actions(tag: &DefineButton2Tag) {
    assert_eq!(tag.actions.len(), 2);
    let first = &tag.actions[0];
    assert!(!first.is_last);
    assert!(first.cond_idle_to_over_down);
    assert!(first.cond_idle_to_over_up);
    assert_eq!(first.cond_key_press, 65);
    assert!(first.cond_over_down_to_idle);
    assert_eq!(first.action_bytes.get_range_data(), vec![0x96, 0x1d]);
    let last = &tag.actions[1];
    assert!(last.is_last);
    assert_eq!(last.action_bytes.get_range_data(), vec![0x00]);

    let mut needed: HashSet<i32> = HashSet::new();
    tag.get_needed_characters(&mut needed);
    assert_eq!(needed, HashSet::from([21]));
}

#[test]
fn define_button2_zero_action_offset() {
    // actionOffset 0: no cond actions read.
    let payload = [
        0x0b, 0x00, 0x00, 0x00, 0x00, 0x01, 0x15, 0x00, 0x02, 0x00, 0x0a, 0xae, 0x80, 0xcf, 0xa0,
        0x4e, 0x60, 0x00,
    ];
    match resolve_tag(&stub_for(34, &payload)) {
        ResolvedTag::DefineButton2(tag) => {
            assert!(!tag.track_as_menu);
            assert_eq!(tag.characters.len(), 1);
            assert!(tag.actions.is_empty());
        }
        other => panic!("expected DefineButton2, got {other:?}"),
    }
}
