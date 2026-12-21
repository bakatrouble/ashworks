// SPDX-License-Identifier: LGPL-3.0-or-later
//! AS1/2 action wire reads and the
//! minimal sequential reader (`readAction` dispatch
//! subset + `readActionList` core).

use std::collections::HashSet;

use ffdec_lib::flash::action::Action;
use ffdec_lib::flash::action::flashlite::{ActionFSCommand2, ActionStrictMode};
use ffdec_lib::flash::action::reader::read_action_list_from_bytes;
use ffdec_lib::flash::action::special::ActionUnknown;
use ffdec_lib::flash::action::swf1::ActionGotoFrame;
use ffdec_lib::flash::action::swf4::jump_if::ActionIf;
use ffdec_lib::flash::action::swf4::push::{ActionPush, PushValue};
use ffdec_lib::flash::action::swf4::{ActionGetURL2, ActionGotoFrame2};
use ffdec_lib::flash::action::swf5::field::{ActionConstantPool, ActionDefineFunction};
use ffdec_lib::flash::action::swf5::{ActionCallFunction, ActionInitObject};
use ffdec_lib::flash::action::swf7::field::ActionDefineFunction2;
use ffdec_lib::flash::action::swf7::try_action::ActionTry;
use ffdec_lib::flash::base_local_data::BaseLocalDataBase;
use ffdec_lib::flash::swf_input_stream::SwfInputStream;
use ffdec_lib::graph::graph_source_item::GraphSourceItem;
use ffdec_lib::graph::graph_target_item::GraphTargetItem;
use ffdec_lib::graph::model::pop_item::PopItem;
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
        std::rc::Rc::from(vec![PushValue::Str("hi".to_string()), PushValue::Int(42)])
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
    // Java getTargetAddress: address + 5 + offset. The
    // +2 target (20) has no action, so Java updateJumps
    // clamps the offset to the last action address (19).
    assert_eq!(if_action.get_target_address(), 19);
    let mut refs = HashSet::new();
    if_action.get_ref(&mut refs);
    assert!(refs.contains(&19));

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
    // 0x02 (no Java dispatch case) reads as ActionUnknown
    // with no payload; 0xFF carries 3 raw bytes; then End.
    let bytes: [u8; 7] = [0x02, 0xFF, 0x03, 0x00, 0x01, 0x02, 0x03];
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

#[test]
fn read_constant_pool_and_define_function_nested() {
    // ConstantPool ["a", "bb"]; Trace; End.
    let bytes: [u8; 12] = [
        0x88, 0x07, 0x00, // ConstantPool, payload 7
        0x02, 0x00, b'a', 0x00, b'b', b'b', 0x00, // count 2
        0x26, 0x00, // Trace, End
    ];
    let list = read_action_list_from_bytes(&bytes, 5);
    let pool = list.actions[0]
        .as_any()
        .downcast_ref::<ActionConstantPool>()
        .expect("first action is a constant pool");
    assert_eq!(pool.constant_pool, vec!["a".to_string(), "bb".to_string()]);
    assert_eq!(pool.content_bytes_length(), 7);
    assert_eq!(pool.java_to_string(), "ConstantPool \"a\", \"bb\"");
    assert_eq!(list.actions[1].get_address(), 10);

    // DefineFunction "f"(["x"], codeSize=3); body
    // Trace/Pop/Return nested in the list; Trace; End.
    let bytes: [u8; 16] = [
        0x9B, 0x08, 0x00, b'f', 0x00, 0x01, 0x00, b'x', 0x00, 0x03, 0x00, // header
        0x26, 0x17, 0x3E, // body (nested)
        0x26, 0x00, // Trace, End
    ];
    let list = read_action_list_from_bytes(&bytes, 5);
    let codes: Vec<i32> = list.actions.iter().map(|a| a.action_code()).collect();
    assert_eq!(codes, vec![0x9B, 0x26, 0x17, 0x3E, 0x26, 0x00]);
    let df = list.actions[0]
        .as_any()
        .downcast_ref::<ActionDefineFunction>()
        .expect("first action is define function");
    assert_eq!(df.function_name, "f");
    assert_eq!(df.param_names, vec!["x".to_string()]);
    assert_eq!(df.code_size, 3);
    assert_eq!(df.get_container_sizes(), vec![3]);
    assert_eq!(df.get_bytes_length(), 11);
    assert_eq!(list.actions[4].get_address(), 14);
}

#[test]
fn dynamic_pop_counts_and_store_register() {
    let local_data = BaseLocalDataBase::new();
    let mut stack = TranslateStack::new(None);
    let call_function = ActionCallFunction::new();
    // Empty stack: Java base count only.
    assert_eq!(call_function.get_stack_pop_count(&local_data, &stack), 2);
    // Non-empty stack (getAsLong defaults to 0 until
    // direct-value items land): still the base count.
    stack.push(ffdec_lib::graph::item_arena::alloc_current(
        Box::new(PopItem::fresh_for_stack()) as Box<dyn GraphTargetItem>,
    ));
    stack.push(ffdec_lib::graph::item_arena::alloc_current(
        Box::new(PopItem::fresh_for_stack()) as Box<dyn GraphTargetItem>,
    ));
    assert_eq!(call_function.get_stack_pop_count(&local_data, &stack), 2);
    let init_object = ActionInitObject::new();
    assert_eq!(init_object.get_stack_pop_count(&local_data, &stack), 1);

    // StoreRegister 3; Return; End.
    let bytes: [u8; 6] = [0x87, 0x01, 0x00, 0x03, 0x3E, 0x00];
    let list = read_action_list_from_bytes(&bytes, 5);
    let store = list.actions[0]
        .as_any()
        .downcast_ref::<ffdec_lib::flash::action::swf5::ActionStoreRegister>()
        .expect("first action is store register");
    assert_eq!(store.register_number, 3);
    assert_eq!(store.java_to_string(), "StoreRegister 3");
    assert_eq!(store.get_stack_pop_count(&local_data, &stack), 1);
    assert_eq!(store.get_stack_push_count(&local_data, &stack), 1);
    let ret = &list.actions[1];
    assert!(ret.is_exit());
    assert_eq!(ret.get_stack_pop_count(&local_data, &stack), 1);
}

#[test]
fn read_define_function2_header_and_body_nested() {
    // DefineFunction2 "g", 1 param (reg 2, "a"),
    // registerCount 4, preloadParent + preloadGlobal,
    // codeSize 2; body Trace/Return nested; Trace; End.
    let bytes: [u8; 19] = [
        0x8E, 0x0C, 0x00, b'g', 0x00, 0x01, 0x00, 0x04, 0x80, 0x01, 0x02, b'a', 0x00, 0x02,
        0x00, // header (payload 12)
        0x26, 0x3E, // body (nested)
        0x26, 0x00, // Trace, End
    ];
    let list = read_action_list_from_bytes(&bytes, 7);
    let codes: Vec<i32> = list.actions.iter().map(|a| a.action_code()).collect();
    assert_eq!(codes, vec![0x8E, 0x26, 0x3E, 0x26, 0x00]);
    let df2 = list.actions[0]
        .as_any()
        .downcast_ref::<ActionDefineFunction2>()
        .expect("first action is define function 2");
    assert_eq!(df2.function_name, "g");
    assert_eq!(df2.param_names, vec!["a".to_string()]);
    assert_eq!(df2.param_registers, vec![2]);
    assert_eq!(df2.register_count, 4);
    assert!(df2.preload_parent_flag);
    assert!(df2.preload_global_flag);
    assert!(!df2.preload_root_flag);
    assert_eq!(df2.code_size, 2);
    assert_eq!(df2.get_container_sizes(), vec![2]);
    assert_eq!(df2.content_bytes_length(), 12);
    assert_eq!(list.actions[3].get_address(), 17);
}

#[test]
fn read_try_catch_in_register_bytes() {
    // Try: catch-in-register + catch + finally,
    // sizes 3/2/1, catch register 5; 6 body bytes
    // nested (Return-terminated parts); Trace; End.
    let bytes: [u8; 18] = [
        0x8F, 0x08, 0x00, 0x07, 0x03, 0x00, 0x02, 0x00, 0x01, 0x00, 0x05, 0x26, 0x17, 0x3E, 0x26,
        0x3E, 0x26, // bodies (nested)
        0x26, // Trace (End appended by reader)
    ];
    // fix length: header 11 + body 6 + trace 1 = 18 -> End appended at 18
    let list = read_action_list_from_bytes(&bytes, 7);
    let try_action = list.actions[0]
        .as_any()
        .downcast_ref::<ActionTry>()
        .expect("first action is try");
    assert!(try_action.catch_in_register_flag);
    assert!(try_action.catch_block_flag);
    assert!(try_action.finally_block_flag);
    assert_eq!(try_action.catch_register, 5);
    assert_eq!(try_action.try_size, 3);
    assert_eq!(try_action.catch_size, 2);
    assert_eq!(try_action.finally_size, 1);
    assert_eq!(try_action.get_container_sizes(), vec![3, 2, 1]);
    assert_eq!(try_action.total_body_size(), 6);
    assert_eq!(try_action.content_bytes_length(), 8);
    assert_eq!(list.actions[1].action_code(), 0x26);
    assert_eq!(list.actions[1].get_address(), 11);
    assert_eq!(list.actions[7].action_code(), 0x26);
    assert_eq!(list.actions[7].get_address(), 17);
}

#[test]
fn read_try_invalid_length_becomes_unknown() {
    // actionLength < 7: Java InvalidActionException ->
    // zero-filled ActionUnknown, payload not consumed;
    // the reader's seek alignment lands Trace at 6.
    let bytes: [u8; 8] = [0x8F, 0x03, 0x00, 9, 9, 9, 0x26, 0x00];
    let list = read_action_list_from_bytes(&bytes, 7);
    let unknown = list.actions[0]
        .as_any()
        .downcast_ref::<ActionUnknown>()
        .expect("invalid try reads as unknown");
    assert_eq!(unknown.action_code(), 0x8F);
    assert_eq!(unknown.unknown_data.get_range_data(), vec![0, 0, 0]);
    assert_eq!(list.actions[1].action_code(), 0x26);
    assert_eq!(list.actions[1].get_address(), 6);
}

#[test]
fn read_strict_mode_and_fscommand2_counts() {
    let local_data = BaseLocalDataBase::new();
    let stack = TranslateStack::new(None);
    let fs = ActionFSCommand2::new("UTF-8");
    assert_eq!(fs.get_stack_pop_count(&local_data, &stack), 2);
    assert_eq!(fs.get_stack_push_count(&local_data, &stack), 1);

    let bytes: [u8; 5] = [0x89, 0x01, 0x00, 0x01, 0x00];
    let list = read_action_list_from_bytes(&bytes, 7);
    let strict = list.actions[0]
        .as_any()
        .downcast_ref::<ActionStrictMode>()
        .expect("first action is strict mode");
    assert_eq!(strict.mode, 1);
    assert_eq!(strict.java_to_string(), "StrictMode 1");
}
