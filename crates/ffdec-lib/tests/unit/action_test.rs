// SPDX-License-Identifier: LGPL-3.0-or-later
//! Slice-6e-59 tests: AS1/2 action wire reads and the
//! minimal sequential reader (`readAction` dispatch
//! subset + `readActionList` core).

use std::collections::HashSet;

use ffdec_lib::flash::action::Action;
use ffdec_lib::flash::action::reader::read_action_list_from_bytes;
use ffdec_lib::flash::action::special::ActionUnknown;
use ffdec_lib::flash::action::swf1::ActionGotoFrame;
use ffdec_lib::flash::action::swf4::jump_if::ActionIf;
use ffdec_lib::flash::action::swf4::push::{ActionPush, PushValue};
use ffdec_lib::flash::action::swf4::{ActionGetURL2, ActionGotoFrame2};
use ffdec_lib::flash::base_local_data::BaseLocalDataBase;
use ffdec_lib::flash::swf_input_stream::SwfInputStream;
use ffdec_lib::graph::graph_source_item::GraphSourceItem;
use ffdec_lib::graph::translate_stack::TranslateStack;

fn class_bytes() -> [u8; 20] {
    // Push "hi", 42; Pop; If +2; Trace; End.
    [
        0x96, 0x09, 0x00, // Push, payload 9
        0x00, b'h', b'i', 0x00, // string "hi"
        0x07, 42, 0, 0, 0,    // int 42
        0x17, // Pop
        0x9D, 0x02, 0x00, 0x02, 0x00, // If +2
        0x26, // Trace
        0x00, // End
    ]
}

#[test]
fn read_action_list_push_pop_if_trace_end() {
    let list = read_action_list_from_bytes(&class_bytes(), 4);
    let codes: Vec<i32> = list.actions.iter().map(|a| a.action_code()).collect();
    assert_eq!(codes, vec![0x96, 0x17, 0x9D, 0x26, 0x00]);
    let addresses: Vec<i64> = list.actions.iter().map(|a| a.get_address()).collect();
    assert_eq!(addresses, vec![0, 12, 13, 18, 19]);

    let push = list.actions[0]
        .as_any()
        .downcast_ref::<ActionPush>()
        .expect("first action is a push");
    assert_eq!(
        push.values,
        vec![PushValue::Str("hi".to_string()), PushValue::Int(42)]
    );
    assert_eq!(push.get_total_action_length(), 12);
    assert_eq!(push.get_bytes_length(), 12);
}

#[test]
fn read_action_list_if_branch_and_stack_counts() {
    let list = read_action_list_from_bytes(&class_bytes(), 4);
    let if_action = list.actions[2]
        .as_any()
        .downcast_ref::<ActionIf>()
        .expect("third action is an if");
    // Java getTargetAddress: address + 5 + offset.
    assert_eq!(if_action.get_target_address(), 20);
    let mut refs = HashSet::new();
    if_action.get_ref(&mut refs);
    assert!(refs.contains(&20));

    let local_data = BaseLocalDataBase::new();
    let stack = TranslateStack::new(None);
    let pop = &list.actions[1];
    assert_eq!(pop.get_stack_pop_count(&local_data, &stack), 1);
    assert_eq!(pop.get_stack_push_count(&local_data, &stack), 0);
    let push = &list.actions[0];
    assert_eq!(push.get_stack_push_count(&local_data, &stack), 2);
    assert!(if_action.is_branch());
    assert!(!if_action.is_jump());

    let end = &list.actions[4];
    assert!(end.is_exit());
    assert!(end.is_ignored());
    assert_eq!(end.java_to_string(), "End");
}

#[test]
fn read_unknown_codes_and_empty_list() {
    // 0x3D (SWF5, uncovered) reads as ActionUnknown with
    // no payload; 0xFF carries 3 raw bytes; then End.
    let bytes: [u8; 7] = [0x3D, 0xFF, 0x03, 0x00, 0x01, 0x02, 0x03];
    // Note: no End terminator; the reader appends one.
    let list = read_action_list_from_bytes(&bytes, 8);
    assert_eq!(list.len(), 3);
    let first = list.actions[0]
        .as_any()
        .downcast_ref::<ActionUnknown>()
        .expect("uncovered code reads as unknown");
    assert_eq!(first.unknown_data.get_length(), 0);
    let second = list.actions[1]
        .as_any()
        .downcast_ref::<ActionUnknown>()
        .expect("second action is unknown");
    assert_eq!(second.unknown_data.get_range_data(), vec![1, 2, 3]);
    assert_eq!(list.actions[2].action_code(), 0);
    assert_eq!(list.actions[2].get_address(), 7);

    let empty = read_action_list_from_bytes(&[], 4);
    assert!(empty.is_empty());
}

#[test]
fn read_goto_frame_geturl2_gotoframe2_flags() {
    // GotoFrame 5.
    let mut sis = SwfInputStream::new(&[0x81, 0x02, 0x00, 0x05, 0x00]);
    let goto = ffdec_lib::flash::action::read_action(&mut sis, 4).expect("goto frame reads");
    let goto = goto
        .as_any()
        .downcast_ref::<ActionGotoFrame>()
        .expect("action is goto frame");
    assert_eq!(goto.frame, 5);
    assert_eq!(goto.java_to_string(), "GotoFrame 5");

    // GetURL2: loadVariables=1, loadTarget=0, reserved=2,
    // sendVarsMethod=2 (POST) -> bits 1 0 0010 10 = 0x8A.
    let mut sis = SwfInputStream::new(&[0x9A, 0x01, 0x00, 0x8A]);
    let get_url2 = ffdec_lib::flash::action::read_action(&mut sis, 4).expect("geturl2 reads");
    let get_url2 = get_url2
        .as_any()
        .downcast_ref::<ActionGetURL2>()
        .expect("action is geturl2");
    assert!(get_url2.load_variables_flag);
    assert!(!get_url2.load_target_flag);
    assert_eq!(get_url2.reserved, 2);
    assert_eq!(get_url2.send_vars_method, ActionGetURL2::POST);

    // GotoFrame2: reserved=0, sceneBiasFlag=0, playFlag=1
    // -> 0x01; no sceneBias payload.
    let mut sis = SwfInputStream::new(&[0x9F, 0x01, 0x00, 0x01]);
    let goto2 = ffdec_lib::flash::action::read_action(&mut sis, 4).expect("goto frame 2 reads");
    let goto2 = goto2
        .as_any()
        .downcast_ref::<ActionGotoFrame2>()
        .expect("action is goto frame 2");
    assert!(goto2.play_flag);
    assert!(!goto2.scene_bias_flag);
    assert_eq!(goto2.scene_bias, 0);
    assert_eq!(goto2.content_bytes_length(), 1);
}

#[test]
fn read_action_eos_yields_none() {
    // Truncated jump payload: Java readAction returns
    // null; the port's read_action returns None.
    let mut sis = SwfInputStream::new(&[0x99, 0x02, 0x00, 0x01]);
    assert!(ffdec_lib::flash::action::read_action(&mut sis, 4).is_none());
    let mut sis = SwfInputStream::new(&[]);
    assert!(ffdec_lib::flash::action::read_action(&mut sis, 4).is_none());
}
