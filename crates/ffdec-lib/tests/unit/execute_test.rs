// SPDX-License-Identifier: LGPL-3.0-or-later
//! Execute-interpreter
//! foundation — `FixItemCounterStack`,
//! `LocalDataArea`, the runtime object model
//! (`ActionScriptObject`/`Array`/`Stage`
//! paths), `BrokenScriptDetector`, and
//! per-action `execute` bodies driven directly.

use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

use ffdec_lib::flash::EcmaValue;
use ffdec_lib::flash::action::action::Action;
use ffdec_lib::flash::action::action::ActionBase;
use ffdec_lib::flash::action::action_script_array::ActionScriptArray;
use ffdec_lib::flash::action::action_script_function::ActionScriptFunction;
use ffdec_lib::flash::action::action_script_object::ActionScriptObject;
use ffdec_lib::flash::action::deobfuscation::BrokenScriptDetector;
use ffdec_lib::flash::action::execute::execute_action;
use ffdec_lib::flash::action::local_data_area::{LocalDataArea, ScriptValue};
use ffdec_lib::flash::action::script_value::{
    value_get_member, value_get_member_path, value_remove_member, value_set_member,
};
use ffdec_lib::flash::action::special::ActionEnd;
use ffdec_lib::flash::action::stage::Stage;
use ffdec_lib::flash::action::swf4::jump_if::{ActionIf, ActionJump};
use ffdec_lib::flash::action::swf4::push::{ActionPush, PushValue};
use ffdec_lib::flash::action::swf4::{ActionAdd, ActionGetVariable, ActionSetVariable};
use ffdec_lib::flash::action::swf5::field::ActionConstantPool;
use ffdec_lib::flash::action::swf5::register::ActionReturn;
use ffdec_lib::flash::action::swf5::{
    ActionAdd2, ActionCallFunction, ActionEquals2, ActionIncrement, ActionInitArray,
    ActionInitObject, ActionLess2,
};
use ffdec_lib::flash::timeline::builder::Timeline;
use ffdec_lib::flash::timeline::depth_state::DepthState;
use ffdec_lib::flash::timeline::frame::Frame;
use ffdec_lib::graph::stage::TimelineLike;
use ffdec_lib::numconv::fix_item_counter_stack::FixItemCounterStack;

fn stage_cell() -> Rc<RefCell<Stage>> {
    Rc::new(RefCell::new(Stage::new(None)))
}

fn num(value: f64) -> ScriptValue {
    ScriptValue::Ecma(EcmaValue::Number(value))
}

fn text(value: &str) -> ScriptValue {
    ScriptValue::Ecma(EcmaValue::Str(value.to_string()))
}

fn push_action(values: Vec<PushValue>) -> Box<dyn Action> {
    let content: i32 = values.iter().map(PushValue::content_bytes_length).sum();
    Box::new(ActionPush {
        base: ActionBase::new(0x96, content, "UTF-8"),
        values: Rc::from(values),
        replacement: None,
        constant_pool: None,
    })
}

#[test]
fn fix_item_counter_stack_tracks_fixed_prefix() {
    let mut stack: FixItemCounterStack<i32> = FixItemCounterStack::new();
    assert!(stack.all_items_fixed());
    stack.push(1);
    stack.push(2);
    stack.push(3);
    assert_eq!(stack.peek_at(1), Some(&3));
    assert_eq!(stack.peek_at(3), Some(&1));
    assert_eq!(stack.pop(), Some(3));
    // fixItemCount lowered to size-after-pop (2);
    // size 2 <= 2 so still all fixed.
    assert!(stack.all_items_fixed());
    stack.push(4);
    assert!(!stack.all_items_fixed());
    assert_eq!(stack.get_fix_item_count(), 2);
    assert_eq!(stack.remove_at(0), Some(1));
    assert_eq!(stack.get_fix_item_count(), 0);
    stack.clear();
    assert!(stack.all_items_fixed());
    assert_eq!(stack.size(), 0);
}

#[test]
fn local_data_area_underflow_and_variables() {
    let mut lda = LocalDataArea::new(stage_cell());
    assert!(lda.stack_is_empty());
    lda.check_stack_size = false;
    // Java: stackIsEmpty reports false when sizes
    // are not checked; pop yields undefined.
    assert!(!lda.stack_is_empty());
    assert!(lda.pop().is_undefined());
    assert_eq!(lda.undefined_count, 1);
    lda.set_local_variable("x", num(3.0));
    assert_eq!(lda.local_variable("x"), Some(num(3.0)));
    assert!(lda.has_local_variable("x"));
    lda.clear();
    assert!(!lda.has_local_variable("x"));
}

#[test]
fn object_member_paths_and_identity() {
    let child = ScriptValue::object(ActionScriptObject::new());
    value_set_member(&child, "leaf", text("hi"));
    let root = ScriptValue::object(ActionScriptObject::new());
    value_set_member(&root, "child", child.clone());
    assert_eq!(value_get_member(&root, "child.leaf"), text("hi"));
    assert_eq!(value_get_member(&root, "/child/leaf"), text("hi"));
    assert!(value_get_member(&root, "child.missing").is_undefined());
    assert!(value_get_member(&root, "missing.deep").is_undefined());
    assert_eq!(
        value_get_member_path(&root, &child),
        Some("child".to_string())
    );
    value_remove_member(&root, "child.leaf");
    assert!(value_get_member(&root, "child.leaf").is_undefined());
}

#[test]
fn array_numeric_dispatch_and_trim() {
    let array = ScriptValue::array(ActionScriptArray::new());
    value_set_member(&array, "2", num(9.0));
    assert_eq!(value_get_member(&array, "2"), num(9.0));
    assert!(value_get_member(&array, "0").is_undefined());
    if let ScriptValue::Array(cell) = &array {
        assert_eq!(cell.borrow().get_length(), 3);
        // Trailing set to undefined trims back.
        cell.borrow_mut()
            .set_value_at_index(2, ScriptValue::undefined());
        assert_eq!(cell.borrow().get_length(), 0);
    }
}

#[test]
fn stage_frame_instance_lookup() {
    let mut frame = Frame::new(0);
    let mut depth_state = DepthState::new(0, 0);
    depth_state.instance_name = Some("hero".to_string());
    frame.layers.insert(3, depth_state);
    let mut timeline = Timeline::default();
    timeline.frames.push(frame);
    let stage = Stage::new(Some(Rc::new(timeline) as Rc<dyn TimelineLike>));
    assert_eq!(stage.enumerate(), vec!["hero".to_string()]);
    let member = stage.get_this_member("hero");
    assert!(matches!(member, Some(ScriptValue::DepthAdapter(_))));
    assert!(stage.get_this_member("other").is_none());
    assert_eq!(stage.get_total_frames(), 1);
}

#[test]
fn broken_script_detector() {
    let detector = BrokenScriptDetector::new();
    assert!(detector.code_is_broken("x\u{00a7}\u{00a7}foo"));
    assert!(!detector.code_is_broken("clean code"));
}

#[test]
fn execute_push_add_and_variables() {
    let mut lda = LocalDataArea::new(stage_cell());
    let push = push_action(vec![PushValue::Int(2), PushValue::Int(3)]);
    assert!(execute_action(&*push, &mut lda));
    assert!(execute_action(&ActionAdd::new(), &mut lda));
    assert_eq!(lda.pop(), num(5.0));
    // SetVariable/GetVariable roundtrip.
    assert!(execute_action(
        &*push_action(vec![PushValue::Str("v".to_string())]),
        &mut lda
    ));
    assert!(execute_action(
        &*push_action(vec![PushValue::Int(7)]),
        &mut lda
    ));
    assert!(execute_action(&ActionSetVariable::new(), &mut lda));
    assert!(execute_action(
        &*push_action(vec![PushValue::Str("v".to_string())]),
        &mut lda
    ));
    assert!(execute_action(&ActionGetVariable::new(), &mut lda));
    assert_eq!(lda.pop(), num(7.0));
}

#[test]
fn execute_add2_string_concat_and_compare() {
    let mut lda = LocalDataArea::new(stage_cell());
    lda.push(text("a"));
    lda.push(num(1.0));
    assert!(execute_action(&ActionAdd2::new(), &mut lda));
    assert_eq!(lda.pop(), text("a1"));
    lda.push(num(2.0));
    lda.push(num(2.0));
    assert!(execute_action(&ActionEquals2::new(), &mut lda));
    assert_eq!(lda.pop(), ScriptValue::Ecma(EcmaValue::Bool(true)));
    lda.push(num(3.0));
    assert!(execute_action(&ActionIncrement::new(), &mut lda));
    assert_eq!(lda.pop(), num(4.0));
    lda.push(num(1.0));
    lda.push(num(2.0));
    assert!(execute_action(&ActionLess2::new(), &mut lda));
    assert_eq!(lda.pop(), ScriptValue::Ecma(EcmaValue::Bool(true)));
}

#[test]
fn execute_constant_pool_and_control() {
    let mut lda = LocalDataArea::new(stage_cell());
    let pool = ActionConstantPool {
        base: ActionBase::new(0x88, 0, "UTF-8"),
        constant_pool: vec!["_global".to_string(), "__resolve".to_string()],
    };
    assert!(execute_action(&pool, &mut lda));
    assert_eq!(
        lda.constant_pool,
        Some(vec!["_global".to_string(), "__resolve".to_string()])
    );
    // Jump sets lda.jump to its target address.
    let mut jump = ActionJump::new(5, "UTF-8");
    jump.base.address = 10;
    assert!(execute_action(&jump, &mut lda));
    assert_eq!(lda.jump, Some(20));
    // If with a false condition leaves jump unset.
    lda.jump = None;
    lda.push(ScriptValue::Ecma(EcmaValue::Bool(false)));
    let mut if_action = ActionIf::new(3, "UTF-8");
    if_action.base.address = 20;
    assert!(execute_action(&if_action, &mut lda));
    assert_eq!(lda.jump, None);
    // Return captures the popped value; End resets it.
    lda.push(num(42.0));
    assert!(execute_action(&ActionReturn::new(), &mut lda));
    assert_eq!(lda.return_value, Some(num(42.0)));
    assert!(execute_action(&ActionEnd::new(), &mut lda));
    assert_eq!(lda.return_value, Some(ScriptValue::undefined()));
}

#[test]
fn execute_init_array_and_object() {
    let mut lda = LocalDataArea::new(stage_cell());
    lda.push(text("a"));
    lda.push(num(1.0));
    lda.push(num(2.0));
    assert!(execute_action(&ActionInitArray::new(), &mut lda));
    let array = lda.pop();
    if let ScriptValue::Array(cell) = &array {
        let array = cell.borrow();
        // Pop order: last pushed first.
        assert_eq!(array.get_value_at_index(0), num(1.0));
        assert_eq!(array.get_value_at_index(1), text("a"));
    } else {
        panic!("expected array value");
    }
    lda.push(text("k"));
    lda.push(num(9.0));
    lda.push(num(1.0));
    assert!(execute_action(&ActionInitObject::new(), &mut lda));
    let object = lda.pop();
    assert_eq!(value_get_member(&object, "k"), num(9.0));
}

#[test]
fn execute_call_function_unknown_and_known() {
    let mut lda = LocalDataArea::new(stage_cell());
    // Stack order (bottom to top): numArgs, name.
    lda.push(num(0.0));
    lda.push(text("nope"));
    assert!(execute_action(&ActionCallFunction::new(), &mut lda));
    assert!(lda.stack.is_empty());
    // Registered function: stage.callFunction stub
    // returns undefined, which is pushed.
    lda.functions
        .push(Rc::new(RefCell::new(ActionScriptFunction::new(
            0,
            0,
            "f",
            Vec::new(),
            HashMap::new(),
        ))));
    lda.push(num(0.0));
    lda.push(text("f"));
    assert!(execute_action(&ActionCallFunction::new(), &mut lda));
    assert_eq!(lda.stack.size(), 1);
    assert!(lda.pop().is_undefined());
}
