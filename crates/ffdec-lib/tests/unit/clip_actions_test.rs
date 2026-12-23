// SPDX-License-Identifier: LGPL-3.0-or-later
//! `CLIPACTIONRECORD` parsing from
//! `ClipActions.records_data` (Java
//! `readCLIPACTIONS`/`readCLIPACTIONRECORD` framing).

use ffdec_lib::flash::action::reader::read_action_list_from_bytes;
use ffdec_lib::flash::action::special::ActionEnd;
use ffdec_lib::flash::helpers::byte_array_range::ByteArrayRange;
use ffdec_lib::flash::types::clip_actions::ClipActions;
use ffdec_lib::flash::types::clip_event_flags::ClipEventFlags;

fn clip_actions(records_data: &[u8]) -> ClipActions {
    ClipActions {
        reserved: 0,
        all_event_flags: ClipEventFlags::default(),
        records_data: ByteArrayRange::new(records_data.to_vec().into()),
    }
}

#[test]
fn records_v5_single_load_record() {
    // flags: load (8th bit) -> [0x01, 0x00]; size 1: End.
    let actions = clip_actions(&[0x01, 0x00, 1, 0, 0, 0, 0x00]);
    let records = actions.records(5);
    assert_eq!(records.len(), 1);
    assert!(records[0].event_flags.clip_event_load());
    assert!(!records[0].event_flags.clip_event_initialize());
    assert_eq!(records[0].key_code, None);
    let list = read_action_list_from_bytes(&records[0].action_bytes.get_range_data(), 5);
    assert_eq!(list.actions.len(), 1);
    assert!(
        list.actions[0]
            .as_any()
            .downcast_ref::<ActionEnd>()
            .is_some()
    );
}

#[test]
fn records_clear_flags_terminate_list() {
    // One load record, then a clear-flags terminator,
    // then a second record that must not be read.
    let actions = clip_actions(&[
        0x01, 0x00, 1, 0, 0, 0, 0x00, // load record
        0x00, 0x00, // clear flags -> stop
        0x02, 0x00, 1, 0, 0, 0, 0x00,
    ]);
    let records = actions.records(5);
    assert_eq!(records.len(), 1);
    assert!(records[0].event_flags.clip_event_load());
}

#[test]
fn records_v6_construct_initialize_with_tail() {
    // records_data starts with the allEventFlags tail
    // (2 bytes, skipped for v6+), then a record:
    // base flags initialize (15th bit -> [0x00, 0x02]),
    // tail: reserved5=0, construct=1, keyPress=0,
    // dragOut=0 -> 0x04, reserved2=0x00; size 1: End.
    let actions = clip_actions(&[
        0x00, 0x00, // allEventFlags tail (skipped)
        0x00, 0x02, 0x04, 0x00, // record flags + tail
        1, 0, 0, 0, 0x00,
    ]);
    let records = actions.records(6);
    assert_eq!(records.len(), 1);
    assert!(records[0].event_flags.clip_event_initialize());
    assert!(records[0].event_flags.clip_event_construct());
    assert!(!records[0].event_flags.clip_event_key_press());
    assert_eq!(records[0].action_bytes.get_range_data(), vec![0x00]);
}

#[test]
fn records_v6_key_press_consumes_key_code() {
    // tail: reserved5=0, construct=0, keyPress=1 ->
    // bits 00000 0 1 0 = 0x02; size covers keyCode+End.
    let actions = clip_actions(&[
        0x00, 0x00, // allEventFlags tail (skipped)
        0x00, 0x00, 0x02, 0x00, // flags: keyPress only
        2, 0, 0, 0,    // size 2 = keyCode + 1 action byte
        0x41, // keyCode 'A'
        0x00, // End
    ]);
    let records = actions.records(6);
    assert_eq!(records.len(), 1);
    assert!(records[0].event_flags.clip_event_key_press());
    assert_eq!(records[0].key_code, Some(0x41));
    assert_eq!(records[0].action_bytes.get_range_data(), vec![0x00]);
}

#[test]
fn records_truncated_tail_dropped() {
    // Declared size exceeds available bytes: the
    // partial record is dropped.
    let actions = clip_actions(&[0x01, 0x00, 9, 0, 0, 0, 0x00]);
    assert!(actions.records(5).is_empty());
    // Empty payload parses to no records.
    assert!(clip_actions(&[]).records(6).is_empty());
}

#[test]
fn calculate_all_event_flags_unions_records() {
    let actions = clip_actions(&[
        0x01, 0x00, 1, 0, 0, 0, 0x00, // load
        0x00, 0x02, 1, 0, 0, 0, 0x00, // initialize
        0x00, 0x00, // terminator
    ]);
    let flags = actions.calculate_all_event_flags(5);
    assert!(flags.clip_event_load());
    assert!(flags.clip_event_initialize());
    assert!(!flags.clip_event_key_up());
}

#[test]
fn get_header_and_key_names() {
    use ffdec_lib::flash::types::clip_actions::{ClipActionRecord, key_to_string, string_to_key};
    let mut load = ClipEventFlags::default();
    load.set_clip_event_load(true);
    assert_eq!(load.get_header(0, false), "onClipEvent(load)");
    let mut multi_wins = ClipEventFlags::default();
    multi_wins.set_clip_event_load(true);
    multi_wins.set_clip_event_press(true);
    assert_eq!(multi_wins.get_header(0, false), "on(press)");
    let mut key_press = ClipEventFlags::default();
    key_press.set_clip_event_key_press(true);
    assert_eq!(key_press.get_header(13, false), "on(keyPress \"<Enter>\")");
    assert_eq!(key_press.get_header(13, true), "on(keyPress Enter)");
    assert_eq!(key_to_string(18), "<Tab>");
    assert_eq!(ClipActionRecord::key_to_string(32), "<Space>");
    assert_eq!(key_to_string(65), "A");
    assert_eq!(string_to_key("<Tab>"), Some(18));
    assert_eq!(string_to_key("x"), Some(120));
    assert_eq!(string_to_key("ab"), None);
}
