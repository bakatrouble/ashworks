// SPDX-License-Identifier: LGPL-3.0-or-later
//! Slice-6e-78 tests: small action support types
//! (exceptions, `ConstantPoolAwareAction`,
//! `SkipNextAction` registry) and the
//! `WaitForFrame`/`WaitForFrame2` translates.

use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::rc::Rc;

use ffdec_lib::flash::action::action_graph::translate::{
    TranslateViaGraphParams, translate_via_graph,
};
use ffdec_lib::flash::action::constant_pool_aware_action::{
    ConstantPoolAwareAction, is_constant_pool_aware,
};
use ffdec_lib::flash::action::constant_pool_too_big_exception::ConstantPoolTooBigException;
use ffdec_lib::flash::action::invalid_action_exception::InvalidActionException;
use ffdec_lib::flash::action::model::clauses::if_frame_loaded_action_item::IfFrameLoadedActionItem;
use ffdec_lib::flash::action::model::direct_value_action_item::DirectValueActionItem;
use ffdec_lib::flash::action::model::operand_items::TraceActionItem;
use ffdec_lib::flash::action::reader::read_action_list_from_bytes;
use ffdec_lib::flash::action::skip_next_action::is_skip_next_action;
use ffdec_lib::flash::action::swf4::push::{ActionPush, PushValue};
use ffdec_lib::flash::action::unknown_action_exception::UnknownActionException;
use ffdec_lib::flash::action::unknown_jump_exception::UnknownJumpException;
use ffdec_lib::graph::graph_target_item::GraphTargetItem;

#[test]
fn exception_types_render_java_messages() {
    assert_eq!(
        UnknownActionException::new(0x9D).to_string(),
        "Unknown opCode: 0x9d"
    );
    assert_eq!(UnknownActionException::new(0x9D).op_code, 0x9D);
    let too_big = ConstantPoolTooBigException::new(70000, 65536);
    assert_eq!(
        too_big.to_string(),
        "Constant pool too big. index=70000, size=65536"
    );
    assert_eq!(too_big.index, 70000);
    assert_eq!(too_big.size, 65536);
    let jump = UnknownJumpException::new(Vec::new(), 42, Vec::new());
    assert_eq!(jump.to_string(), "Unknown jump to 42");
    assert_eq!(jump.addr, 42);
    assert!(jump.stack.is_empty() && jump.output.is_empty());
    assert_eq!(InvalidActionException.to_string(), "Invalid action");
    let _: &dyn std::error::Error = &InvalidActionException;
    let _: &dyn std::error::Error = &too_big;
}

#[test]
fn constant_pool_aware_trait_roundtrip() {
    // Push "x"; End — first action is the push.
    let bytes: [u8; 7] = [0x96, 0x03, 0x00, 0x00, b'x', 0x00, 0x00];
    let mut list = read_action_list_from_bytes(&bytes, 5);
    assert!(is_constant_pool_aware(list.actions[0].as_any()));
    let push = list.actions[0]
        .as_any_mut()
        .downcast_mut::<ActionPush>()
        .expect("first action is push");
    assert_eq!(push.get_constant_pool(), None);
    push.set_constant_pool(vec!["a".to_string(), "b".to_string()]);
    assert_eq!(
        push.get_constant_pool(),
        Some(["a".to_string(), "b".to_string()].as_slice())
    );
    // Registry answers false for non-implementors and the
    // skip-next registry is empty until profile actions.
    assert!(!is_constant_pool_aware(
        TraceActionItem::new(None, None, dv_str("x")).as_any()
    ));
    assert!(!is_skip_next_action(list.actions[0].as_any()));
}

fn dv_str(s: &str) -> Box<dyn GraphTargetItem> {
    Box::new(DirectValueActionItem::new_value(PushValue::Str(
        s.to_string(),
    )))
}

fn translate_full(params: &TranslateViaGraphParams) -> Vec<Box<dyn GraphTargetItem>> {
    match translate_via_graph(params) {
        Ok((ret, _captured)) => ret,
        Err(failure) => {
            let mut retry = params.clone();
            retry.second_pass_data = Some(failure.data);
            translate_via_graph(&retry)
                .ok()
                .map_or_else(Vec::new, |(ret, _captured)| ret)
        }
    }
}

fn params_for(bytes: &[u8], version: i32) -> TranslateViaGraphParams {
    let list = read_action_list_from_bytes(bytes, version);
    TranslateViaGraphParams {
        used_deobfuscations: HashSet::new(),
        needs_uninitialized_class_fields_detection: false,
        uninitialized_class_traits: HashMap::new(),
        second_pass_data: None,
        inside_do_init_action: false,
        inside_function: false,
        register_names: Rc::new(RefCell::new(HashMap::new())),
        variables: Rc::new(RefCell::new(HashMap::new())),
        functions: Rc::new(RefCell::new(HashMap::new())),
        code: Rc::new(RefCell::new(list.actions)),
        version,
        static_operation: 0,
        path: "test".to_string(),
        charset: "UTF-8".to_string(),
        start_ip: 0,
        register_usage: None,
        complete_code: None,
        skip_final_process: false,
    }
}

fn find_if_frame_loaded(items: &[Box<dyn GraphTargetItem>]) -> Option<&IfFrameLoadedActionItem> {
    items
        .iter()
        .find_map(|item| item.as_any().downcast_ref::<IfFrameLoadedActionItem>())
}

#[test]
fn wait_for_frame2_translates_skipped_body() {
    // Push 3; WaitForFrame2 skip=2; Push "loaded"; Trace; End.
    let mut bytes: Vec<u8> = Vec::new();
    bytes.extend_from_slice(&[0x96, 0x05, 0x00, 0x07, 0x03, 0x00, 0x00, 0x00]);
    bytes.extend_from_slice(&[0x8D, 0x01, 0x00, 0x02]);
    bytes.extend_from_slice(&[0x96, 0x08, 0x00, 0x00]);
    bytes.extend_from_slice(b"loaded");
    bytes.push(0x00);
    bytes.push(0x26); // Trace
    bytes.push(0x00); // End
    let params = params_for(&bytes, 5);
    let ret = translate_full(&params);
    let item = find_if_frame_loaded(&ret).expect("IfFrameLoaded present");
    assert!(
        item.get_actions()
            .iter()
            .any(|a| a.as_any().downcast_ref::<TraceActionItem>().is_some())
    );
    let frame = item
        .get_frame()
        .as_any()
        .downcast_ref::<DirectValueActionItem>()
        .expect("frame is direct value");
    assert!(matches!(frame.value, PushValue::Int(3)));
}

#[test]
fn wait_for_frame_translates_skipped_body() {
    // WaitForFrame frame=2 skip=2; Push "loaded"; Trace; End.
    let mut bytes: Vec<u8> = Vec::new();
    bytes.extend_from_slice(&[0x8A, 0x03, 0x00, 0x02, 0x00, 0x02]);
    bytes.extend_from_slice(&[0x96, 0x08, 0x00, 0x00]);
    bytes.extend_from_slice(b"loaded");
    bytes.push(0x00);
    bytes.push(0x26); // Trace
    bytes.push(0x00); // End
    let params = params_for(&bytes, 4);
    let ret = translate_full(&params);
    let item = find_if_frame_loaded(&ret).expect("IfFrameLoaded present");
    assert!(
        item.get_actions()
            .iter()
            .any(|a| a.as_any().downcast_ref::<TraceActionItem>().is_some())
    );
    let frame = item
        .get_frame()
        .as_any()
        .downcast_ref::<DirectValueActionItem>()
        .expect("frame is direct value");
    // Java pushes (long) frame + 1.
    assert!(matches!(frame.value, PushValue::Int(3)));
}
