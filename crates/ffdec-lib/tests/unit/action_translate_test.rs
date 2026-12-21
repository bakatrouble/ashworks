// SPDX-License-Identifier: LGPL-3.0-or-later
//! SWF4 action translate wiring
//! (stack in -> model items out).

use std::collections::{HashMap, HashSet};

use ffdec_lib::flash::EcmaValue;
use ffdec_lib::flash::action::action::Action;
use ffdec_lib::flash::action::action_local_data::ActionLocalData;
use ffdec_lib::flash::action::model::direct_value_action_item::DirectValueActionItem;
use ffdec_lib::flash::action::model::{
    GetVariableActionItem, IncrementActionItem, PostIncrementActionItem,
};
use ffdec_lib::flash::action::swf4::field::ActionGetURL2;
use ffdec_lib::flash::action::swf4::push::PushValue;
use ffdec_lib::flash::action::swf4::{
    ActionAdd, ActionGetProperty, ActionGetTime, ActionGetVariable, ActionPop, ActionPush,
    ActionSetVariable, ActionStartDrag, ActionTrace,
};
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

fn int_value(number: i64) -> ffdec_lib::graph::item_arena::ItemId {
    ffdec_lib::graph::item_arena::alloc_current(Box::new(DirectValueActionItem::new_value(
        PushValue::Int(number),
    )))
}

fn str_value(text: &str) -> ffdec_lib::graph::item_arena::ItemId {
    ffdec_lib::graph::item_arena::alloc_current(Box::new(DirectValueActionItem::new_value(
        PushValue::Str(text.to_string()),
    )))
}

fn run(
    action: &dyn Action,
    stack: &mut TranslateStack,
    output: &mut Vec<ffdec_lib::graph::item_arena::ItemId>,
) {
    let mut data = local_data();
    let taken = ffdec_lib::graph::item_arena::ids_to_boxes(&std::mem::take(output))
        .into_iter()
        .map(ffdec_lib::ir::node::Node::from_legacy)
        .collect();
    stack.set_connected_output(0, taken, None);
    action.action_translate(&mut data, stack, output, 0, "");
    *output = ffdec_lib::graph::item_arena::ids_from_boxes(
        stack
            .take_connected_output()
            .unwrap_or_default()
            .into_iter()
            .map(ffdec_lib::ir::node::Node::into_legacy)
            .collect(),
    );
}

fn render_at(output: &[ffdec_lib::graph::item_arena::ItemId], index: usize) -> String {
    let arena = ffdec_lib::graph::item_arena::current_arena().expect("unit arena");
    render(arena.borrow().get(output[index]))
}

#[test]
fn swf4_translate_binary_and_unary() {
    let mut stack = TranslateStack::new(None);
    let mut output: Vec<ffdec_lib::graph::item_arena::ItemId> = Vec::new();
    stack.push(ffdec_lib::graph::item_arena::alloc_current(
        ffdec_lib::graph::item_arena::clone_id(int_value(1)),
    ));
    stack.push(ffdec_lib::graph::item_arena::alloc_current(
        ffdec_lib::graph::item_arena::clone_id(int_value(2)),
    ));
    run(&ActionAdd::new(), &mut stack, &mut output);
    let top = stack.peek_ref_rc().expect("add result on stack");
    assert_eq!(render(&**top), "1 + 2");
    assert_eq!(top.get_result(), Some(EcmaValue::Number(3.0)));

    let mut stack = TranslateStack::new(None);
    stack.push(ffdec_lib::graph::item_arena::alloc_current(
        ffdec_lib::graph::item_arena::clone_id(int_value(5)),
    ));
    run(&ActionGetTime::new(), &mut stack, &mut output);
    assert_eq!(
        render(&**stack.peek_ref_rc().expect("getTimer")),
        "getTimer()"
    );
}

#[test]
fn swf4_translate_push() {
    let mut stack = TranslateStack::new(None);
    let mut output: Vec<ffdec_lib::graph::item_arena::ItemId> = Vec::new();
    let mut local = local_data();
    let push = ActionPush {
        base: ffdec_lib::flash::action::action::ActionBase::new(0x96, 0, "UTF-8"),
        values: std::rc::Rc::from(vec![
            PushValue::Int(7),
            PushValue::Str("s".to_string()),
            PushValue::Bool(true),
        ]),
        replacement: None,
        constant_pool: None,
    };
    push.action_translate(&mut local, &mut stack, &mut output, 0, "");
    assert_eq!(stack.size(), 3);
    assert_eq!(render(&**stack.peek_ref_rc().expect("top")), "true");
}

#[test]
fn swf4_translate_get_variable() {
    let mut stack = TranslateStack::new(None);
    let mut output: Vec<ffdec_lib::graph::item_arena::ItemId> = Vec::new();
    stack.push(ffdec_lib::graph::item_arena::alloc_current(
        ffdec_lib::graph::item_arena::clone_id(str_value("myVar")),
    ));
    run(&ActionGetVariable::new(), &mut stack, &mut output);
    let top = stack.peek_ref_rc().expect("variable item");
    assert!(
        top.as_any()
            .downcast_ref::<GetVariableActionItem>()
            .is_some()
    );
    assert_eq!(render(&**top), "myVar");

    let mut stack = TranslateStack::new(None);
    stack.push(ffdec_lib::graph::item_arena::alloc_current(
        ffdec_lib::graph::item_arena::clone_id(str_value("/:$version")),
    ));
    run(&ActionGetVariable::new(), &mut stack, &mut output);
    assert_eq!(
        render(&**stack.peek_ref_rc().expect("version item")),
        "getVersion()"
    );
}

#[test]
fn swf4_translate_set_variable_and_postincrement() {
    let mut stack = TranslateStack::new(None);
    let mut output: Vec<ffdec_lib::graph::item_arena::ItemId> = Vec::new();
    stack.push(ffdec_lib::graph::item_arena::alloc_current(
        ffdec_lib::graph::item_arena::clone_id(str_value("x")),
    ));
    stack.push(ffdec_lib::graph::item_arena::alloc_current(
        ffdec_lib::graph::item_arena::clone_id(int_value(5)),
    ));
    run(&ActionSetVariable::new(), &mut stack, &mut output);
    assert_eq!(output.len(), 1);
    assert_eq!(render_at(&output, 0), "x = 5");

    // x++; via Increment(GetVariable x) assigned back to x.
    let mut stack = TranslateStack::new(None);
    let mut output: Vec<ffdec_lib::graph::item_arena::ItemId> = Vec::new();
    let get_var: Box<dyn GraphTargetItem> = Box::new(GetVariableActionItem::new(
        None,
        None,
        ffdec_lib::graph::item_arena::alloc_current(ffdec_lib::graph::item_arena::clone_id(
            str_value("x"),
        )),
    ));
    stack.push(ffdec_lib::graph::item_arena::alloc_current(
        ffdec_lib::graph::item_arena::clone_id(str_value("x")),
    ));
    stack.push(ffdec_lib::graph::item_arena::alloc_current(Box::new(
        IncrementActionItem::new(
            None,
            None,
            ffdec_lib::graph::item_arena::alloc_current(get_var),
        ),
    )));
    run(&ActionSetVariable::new(), &mut stack, &mut output);
    assert_eq!(output.len(), 1);
    assert!(
        ffdec_lib::graph::item_arena::current_arena().is_some_and(|arena| arena
            .borrow()
            .get(output[0])
            .as_any()
            .downcast_ref::<PostIncrementActionItem>()
            .is_some())
    );
    assert_eq!(render_at(&output, 0), "x++");
}

#[test]
fn swf4_translate_pop_trace_and_start_drag() {
    let mut stack = TranslateStack::new(None);
    let mut output: Vec<ffdec_lib::graph::item_arena::ItemId> = Vec::new();
    stack.push(ffdec_lib::graph::item_arena::alloc_current(
        ffdec_lib::graph::item_arena::clone_id(int_value(5)),
    ));
    run(&ActionPop::new(), &mut stack, &mut output);
    assert!(output.is_empty(), "literal pop elides output");
    assert!(stack.is_empty());

    let mut stack = TranslateStack::new(None);
    let mut output: Vec<ffdec_lib::graph::item_arena::ItemId> = Vec::new();
    stack.push(ffdec_lib::graph::item_arena::alloc_current(
        ffdec_lib::graph::item_arena::clone_id(int_value(5)),
    ));
    run(&ActionTrace::new(), &mut stack, &mut output);
    assert_eq!(render_at(&output, 0), "trace(5)");

    // Zero constrain suppresses the bounds pops.
    let mut stack = TranslateStack::new(None);
    let mut output: Vec<ffdec_lib::graph::item_arena::ItemId> = Vec::new();
    for item in [int_value(0), int_value(1), str_value("mc")] {
        stack.push(ffdec_lib::graph::item_arena::alloc_current(
            ffdec_lib::graph::item_arena::clone_id(item),
        ));
    }
    run(&ActionStartDrag::new(), &mut stack, &mut output);
    assert_eq!(render_at(&output, 0), "startDrag(\"mc\",1)");
}

#[test]
fn swf4_translate_get_property_and_get_url2() {
    let mut stack = TranslateStack::new(None);
    let mut output: Vec<ffdec_lib::graph::item_arena::ItemId> = Vec::new();
    stack.push(ffdec_lib::graph::item_arena::alloc_current(
        ffdec_lib::graph::item_arena::clone_id(str_value("obj")),
    ));
    stack.push(ffdec_lib::graph::item_arena::alloc_current(
        ffdec_lib::graph::item_arena::clone_id(int_value(0)),
    ));
    run(&ActionGetProperty::new(), &mut stack, &mut output);
    let top = stack.peek_ref_rc().expect("property item");
    assert_eq!(render(&**top), "getProperty(\"obj\", _X)");

    let mut stack = TranslateStack::new(None);
    let mut output: Vec<ffdec_lib::graph::item_arena::ItemId> = Vec::new();
    stack.push(ffdec_lib::graph::item_arena::alloc_current(
        ffdec_lib::graph::item_arena::clone_id(str_value("http://x")),
    ));
    stack.push(ffdec_lib::graph::item_arena::alloc_current(
        ffdec_lib::graph::item_arena::clone_id(str_value("t")),
    ));
    let action = ActionGetURL2::new(0, false, true, "UTF-8");
    run(&action, &mut stack, &mut output);
    assert_eq!(render_at(&output, 0), "loadMovie(\"http://x\",\"t\")");
}
