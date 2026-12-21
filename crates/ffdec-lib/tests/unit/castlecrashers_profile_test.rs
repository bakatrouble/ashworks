// SPDX-License-Identifier: LGPL-3.0-or-later
//! Castle Crashers profile actions
//! (`flash/action/profile/castlecrashers/*` +
//! `ToBooleanActionItem`).

use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::rc::Rc;

use ffdec_lib::flash::EcmaValue;
use ffdec_lib::flash::action::action::Action;
use ffdec_lib::flash::action::action_local_data::ActionLocalData;
use ffdec_lib::flash::action::action_script_object::ActionScriptObject;
use ffdec_lib::flash::action::constant_pool_aware_action::{
    ConstantPoolAwareAction, is_constant_pool_aware,
};
use ffdec_lib::flash::action::local_data_area::{LocalDataArea, ScriptValue};
use ffdec_lib::flash::action::model::GetVariableActionItem;
use ffdec_lib::flash::action::model::direct_value_action_item::DirectValueActionItem;
use ffdec_lib::flash::action::model::profile::castlecrashers::ToBooleanActionItem;
use ffdec_lib::flash::action::model::timer_items::GetVersionActionItem;
use ffdec_lib::flash::action::profile::castlecrashers::{
    ActionPushDefineLocal, ActionPushGetMember, ActionPushGetVariable, ActionPushGetVariable2,
    ActionPushSetMember, ActionToBoolean,
};
use ffdec_lib::flash::action::skip_next_action::is_skip_next_action;
use ffdec_lib::flash::action::stage::Stage;
use ffdec_lib::flash::action::swf4::push::PushValue;
use ffdec_lib::flash::swf_input_stream::SwfInputStream;
use ffdec_lib::graph::graph_target_item::GraphTargetItem;
use ffdec_lib::graph::model::local_data::LocalData;
use ffdec_lib::graph::translate_stack::TranslateStack;

fn local_data() -> ActionLocalData {
    ActionLocalData::new(
        None,
        false,
        HashMap::new(),
        HashSet::new(),
        Vec::new(),
        Vec::new(),
    )
}

fn render(item: &dyn GraphTargetItem) -> String {
    let data = LocalData::new();
    let writer = item.tokens(&data).render_as3();
    writer.as_str().to_string()
}

fn int_value(number: i64) -> Box<dyn GraphTargetItem> {
    Box::new(DirectValueActionItem::new_value(PushValue::Int(number)))
}

fn str_value(text: &str) -> Box<dyn GraphTargetItem> {
    Box::new(DirectValueActionItem::new_value(PushValue::Str(
        text.to_string(),
    )))
}

fn run(
    action: &dyn Action,
    data: &mut ActionLocalData,
    stack: &mut TranslateStack,
    output: &mut Vec<ffdec_lib::graph::item_arena::ItemId>,
) {
    let taken = ffdec_lib::graph::item_arena::ids_to_boxes(&std::mem::take(output))
        .into_iter()
        .map(ffdec_lib::ir::node::Node::from_legacy)
        .collect();
    stack.set_connected_output(0, taken, None);
    action.action_translate(data, stack, output, 0, "");
    let mut all = stack.take_connected_output().unwrap_or_default();
    all.extend(
        ffdec_lib::graph::item_arena::ids_to_boxes(&std::mem::take(output))
            .into_iter()
            .map(ffdec_lib::ir::node::Node::from_legacy),
    );
    all.append(&mut stack.output_queue);
    *output = ffdec_lib::graph::item_arena::ids_from_boxes(
        all.into_iter()
            .map(ffdec_lib::ir::node::Node::into_legacy)
            .collect(),
    );
}

fn lda() -> LocalDataArea {
    LocalDataArea::new_with_preserve_order(Rc::new(RefCell::new(Stage::new(None))), true)
}

#[test]
fn cc_to_boolean_translate_prints_and_results() {
    let mut stack = TranslateStack::new(None);
    let mut output: Vec<ffdec_lib::graph::item_arena::ItemId> = Vec::new();
    let mut data = local_data();
    stack.push(ffdec_lib::graph::item_arena::alloc_current(int_value(5)));
    run(&ActionToBoolean::new(), &mut data, &mut stack, &mut output);
    let top = stack.peek_ref_rc().expect("converted value");
    assert_eq!(render(&**top), "Boolean(5)");
    assert_eq!(top.get_result(), Some(EcmaValue::Bool(true)));
    assert!(top.as_any().downcast_ref::<ToBooleanActionItem>().is_some());
    // Java invert builds NotItem over the operand.
    let inverted = top.invert(
        None,
        ffdec_lib::graph::item_arena::alloc_current(top.clone_box()),
    );
    assert_eq!(
        render(&**ffdec_lib::graph::unit_arena::must_rc(inverted)),
        "!5"
    );
}

#[test]
fn cc_to_boolean_execute() {
    let action = ActionToBoolean::new();
    let mut area = lda();
    assert!(!action.action_execute(&mut area));
    area.push(ScriptValue::Ecma(EcmaValue::Number(0.0)));
    assert!(action.action_execute(&mut area));
    assert_eq!(area.pop(), ScriptValue::Ecma(EcmaValue::Bool(false)));
    area.push(ScriptValue::Ecma(EcmaValue::Str("x".to_string())));
    assert!(action.action_execute(&mut area));
    assert_eq!(area.pop(), ScriptValue::Ecma(EcmaValue::Bool(true)));
}

#[test]
fn cc_push_get_variable_translate() {
    let mut stack = TranslateStack::new(None);
    let mut output: Vec<ffdec_lib::graph::item_arena::ItemId> = Vec::new();
    let mut data = local_data();
    data.variables.borrow_mut().insert(
        "xyz".to_string(),
        ffdec_lib::graph::item_arena::alloc_current(int_value(42)),
    );
    run(
        &ActionPushGetVariable::new(PushValue::Str("xyz".to_string())),
        &mut data,
        &mut stack,
        &mut output,
    );
    let top = stack.peek_ref_rc().expect("variable");
    assert!(
        top.as_any()
            .downcast_ref::<GetVariableActionItem>()
            .is_some()
    );
    assert_eq!(render(&**top), "xyz");
    let item = top
        .as_any()
        .downcast_ref::<GetVariableActionItem>()
        .expect("variable item");
    let computed = item.computed_value().expect("computed value cached");
    assert_eq!(
        render(&**ffdec_lib::graph::unit_arena::must_rc(computed)),
        "42"
    );

    let mut stack = TranslateStack::new(None);
    let mut data = local_data();
    run(
        &ActionPushGetVariable::new(PushValue::Str("/:$version".to_string())),
        &mut data,
        &mut stack,
        &mut output,
    );
    let top = stack.peek_ref_rc().expect("version");
    assert!(
        top.as_any()
            .downcast_ref::<GetVersionActionItem>()
            .is_some()
    );
}

#[test]
fn cc_push_get_variable2_translate() {
    let mut stack = TranslateStack::new(None);
    let mut output: Vec<ffdec_lib::graph::item_arena::ItemId> = Vec::new();
    let mut data = local_data();
    run(
        &ActionPushGetVariable2::new(Some(PushValue::Int(7)), PushValue::Str("xyz".to_string())),
        &mut data,
        &mut stack,
        &mut output,
    );
    let top = stack.pop().expect("variable on top");
    assert_eq!(
        ffdec_lib::graph::item_arena::with_item(top, |item| render(item)).unwrap_or_default(),
        "xyz"
    );
    let under = stack.pop().expect("pushed value under");
    assert_eq!(
        ffdec_lib::graph::item_arena::with_item(under, |item| render(item)).unwrap_or_default(),
        "7"
    );
}

#[test]
fn cc_push_get_member_translate_and_execute() {
    let mut stack = TranslateStack::new(None);
    let mut output: Vec<ffdec_lib::graph::item_arena::ItemId> = Vec::new();
    let mut data = local_data();
    stack.push(ffdec_lib::graph::item_arena::alloc_current(str_value(
        "obj",
    )));
    run(
        &ActionPushGetMember::new(Some(PushValue::Str("field".to_string()))),
        &mut data,
        &mut stack,
        &mut output,
    );
    let top = stack.peek_ref_rc().expect("member");
    assert_eq!(render(&**top), "\"obj\".field");

    let action = ActionPushGetMember::new(Some(PushValue::Str("field".to_string())));
    let mut area = lda();
    assert!(!action.action_execute(&mut area));
    let mut object = ActionScriptObject::new();
    object.set_own_member("field", ScriptValue::Ecma(EcmaValue::Number(99.0)));
    area.push(ScriptValue::object(object));
    assert!(action.action_execute(&mut area));
    assert_eq!(area.pop(), ScriptValue::Ecma(EcmaValue::Number(99.0)));
}

#[test]
fn cc_push_set_member_execute_and_translate() {
    let action = ActionPushSetMember::new(
        Some(PushValue::Str("field".to_string())),
        Some(PushValue::Int(3)),
    );
    let mut area = lda();
    let object = Rc::new(RefCell::new(ActionScriptObject::new()));
    area.push(ScriptValue::Object(object.clone()));
    assert!(action.action_execute(&mut area));
    let stored = object.borrow().get_own_members();
    assert_eq!(
        stored,
        vec![(
            "field".to_string(),
            ScriptValue::Ecma(EcmaValue::Number(3.0))
        )]
    );

    let mut stack = TranslateStack::new(None);
    let mut output: Vec<ffdec_lib::graph::item_arena::ItemId> = Vec::new();
    let mut data = local_data();
    stack.push(ffdec_lib::graph::item_arena::alloc_current(str_value(
        "obj",
    )));
    run(&action, &mut data, &mut stack, &mut output);
    let arena = ffdec_lib::graph::item_arena::current_arena().expect("unit arena");
    let arena = arena.borrow();
    let text = output
        .iter()
        .map(|id| render(arena.get(*id)))
        .collect::<Vec<_>>()
        .join(" ");
    assert!(text.contains(".field"), "{text}");
}

#[test]
fn cc_push_define_local_translate_and_execute() {
    let action =
        ActionPushDefineLocal::new(PushValue::Str("v".to_string()), Some(PushValue::Int(9)));
    let mut stack = TranslateStack::new(None);
    let mut output: Vec<ffdec_lib::graph::item_arena::ItemId> = Vec::new();
    let mut data = local_data();
    run(&action, &mut data, &mut stack, &mut output);
    assert!(data.variables.borrow().contains_key("v"));
    assert!(!output.is_empty());

    let mut area = lda();
    assert!(action.action_execute(&mut area));
    assert_eq!(
        area.local_variable("v"),
        Some(ScriptValue::Ecma(EcmaValue::Number(9.0)))
    );
}

#[test]
fn cc_stream_constructors_and_strings() {
    let mut sis = SwfInputStream::new(&[0x00, b'x', 0x00]);
    let action = ActionPushGetVariable::from_stream(&mut sis, 3).expect("stream action");
    assert_eq!(action.name, PushValue::Str("x".to_string()));
    assert_eq!(action.java_to_string(), "CC_PushGetVariable \"x\"");
    assert_eq!(action.content_bytes_length(), 3);

    let mut sis = SwfInputStream::new(&[0x08, 0x05]);
    let mut action = ActionPushGetVariable::from_stream(&mut sis, 2).expect("stream action");
    action.set_constant_pool((0..10).map(|i| format!("k{i}")).collect());
    assert_eq!(action.java_to_string(), "CC_PushGetVariable \"k5\"");

    let mut sis = SwfInputStream::new(&[0x07, 42, 0, 0, 0]);
    let member = ActionPushGetMember::from_stream(&mut sis, 5).expect("stream action");
    assert_eq!(member.member_name, Some(PushValue::Int(42)));
    assert_eq!(member.content_bytes_length(), 5);
    assert_eq!(member.java_to_string(), "CC_PushGetMember 42");

    let to_boolean = ActionToBoolean::new();
    assert_eq!(to_boolean.action_code(), 0x70);
    assert_eq!(to_boolean.java_to_string(), "CC_ToBoolean");
}

#[test]
fn cc_registries_and_stack_counts() {
    assert!(is_skip_next_action(ActionToBoolean::new().as_any()));
    assert!(is_skip_next_action(
        ActionPushGetVariable::new(PushValue::Undefined).as_any()
    ));
    assert!(is_skip_next_action(
        ActionPushGetVariable2::new(None, PushValue::Undefined).as_any()
    ));
    assert!(is_skip_next_action(ActionPushGetMember::new(None).as_any()));
    assert!(is_skip_next_action(
        ActionPushSetMember::new(None, None).as_any()
    ));
    assert!(is_skip_next_action(
        ActionPushDefineLocal::new(PushValue::Undefined, None).as_any()
    ));

    assert!(is_constant_pool_aware(
        ActionPushGetVariable::new(PushValue::Undefined).as_any()
    ));
    assert!(is_constant_pool_aware(
        ActionPushDefineLocal::new(PushValue::Undefined, None).as_any()
    ));
    assert!(!is_constant_pool_aware(ActionToBoolean::new().as_any()));

    let data = local_data();
    let stack = TranslateStack::new(None);
    let gv = ActionPushGetVariable::new(PushValue::Undefined);
    assert_eq!(gv.action_stack_push_count(&data, &stack), 1);
    assert_eq!(gv.action_stack_pop_count(&data, &stack), 0);
    let sm = ActionPushSetMember::new(None, None);
    assert_eq!(sm.action_stack_pop_count(&data, &stack), 1);
    assert_eq!(sm.action_stack_push_count(&data, &stack), 0);
}
