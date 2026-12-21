// SPDX-License-Identifier: LGPL-3.0-or-later
//! SWF5/SWF6/SWF7/flashlite action
//! translate wiring.

use std::collections::{HashMap, HashSet};

use ffdec_lib::flash::action::action::Action;
use ffdec_lib::flash::action::action_local_data::ActionLocalData;
use ffdec_lib::flash::action::flashlite::{ActionFSCommand2, ActionStrictMode};
use ffdec_lib::flash::action::model::GetMemberActionItem;
use ffdec_lib::flash::action::model::direct_value_action_item::DirectValueActionItem;
use ffdec_lib::flash::action::swf4::push::PushValue;
use ffdec_lib::flash::action::swf5::{
    ActionAdd2, ActionCallFunction, ActionCallMethod, ActionDefineLocal, ActionEnumerate,
    ActionGetMember, ActionInitArray, ActionPushDuplicate, ActionReturn, ActionSetMember,
    ActionStackSwap, ActionStoreRegister,
};
use ffdec_lib::flash::action::swf6::ActionGreater;
use ffdec_lib::flash::action::swf7::{ActionCastOp, ActionExtends};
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

fn render_at(output: &[ffdec_lib::graph::item_arena::ItemId], index: usize) -> String {
    let arena = ffdec_lib::graph::item_arena::current_arena().expect("unit arena");
    render(arena.borrow().get(output[index]))
}

#[test]
fn swf5_translate_add2_getmember_greater() {
    let mut stack = TranslateStack::new(None);
    let mut output: Vec<ffdec_lib::graph::item_arena::ItemId> = Vec::new();
    stack.push(ffdec_lib::graph::item_arena::alloc_current(int_value(1)));
    stack.push(ffdec_lib::graph::item_arena::alloc_current(int_value(2)));
    run(&ActionAdd2::new(), &mut stack, &mut output);
    assert_eq!(render(&**stack.peek_ref_rc().expect("sum")), "1 + 2");

    let mut stack = TranslateStack::new(None);
    stack.push(ffdec_lib::graph::item_arena::alloc_current(str_value(
        "obj",
    )));
    stack.push(ffdec_lib::graph::item_arena::alloc_current(str_value(
        "field",
    )));
    run(&ActionGetMember::new(), &mut stack, &mut output);
    assert_eq!(
        render(&**stack.peek_ref_rc().expect("member")),
        "\"obj\".field"
    );

    let mut stack = TranslateStack::new(None);
    stack.push(ffdec_lib::graph::item_arena::alloc_current(int_value(1)));
    stack.push(ffdec_lib::graph::item_arena::alloc_current(int_value(2)));
    run(&ActionGreater::new(), &mut stack, &mut output);
    assert_eq!(render(&**stack.peek_ref_rc().expect("gt")), "1 > 2");
}

#[test]
fn swf5_translate_calls_and_init() {
    let mut stack = TranslateStack::new(None);
    let mut output: Vec<ffdec_lib::graph::item_arena::ItemId> = Vec::new();
    // args pushed 1, 2 then count, then name on top.
    stack.push(ffdec_lib::graph::item_arena::alloc_current(int_value(1)));
    stack.push(ffdec_lib::graph::item_arena::alloc_current(int_value(2)));
    stack.push(ffdec_lib::graph::item_arena::alloc_current(int_value(2)));
    stack.push(ffdec_lib::graph::item_arena::alloc_current(str_value("f")));
    run(&ActionCallFunction::new(), &mut stack, &mut output);
    assert_eq!(render(&**stack.peek_ref_rc().expect("call")), "f(2,1)");

    let mut stack = TranslateStack::new(None);
    stack.push(ffdec_lib::graph::item_arena::alloc_current(int_value(0)));
    stack.push(ffdec_lib::graph::item_arena::alloc_current(str_value(
        "obj",
    )));
    stack.push(ffdec_lib::graph::item_arena::alloc_current(str_value(
        "__get__field",
    )));
    run(&ActionCallMethod::new(), &mut stack, &mut output);
    let top = stack.peek_ref_rc().expect("getter member");
    assert!(
        top.as_any()
            .downcast_ref::<GetMemberActionItem>()
            .is_some_and(|gm| gm.is_getter)
    );
    assert_eq!(render(&**top), "\"obj\".field");

    let mut stack = TranslateStack::new(None);
    stack.push(ffdec_lib::graph::item_arena::alloc_current(int_value(1)));
    stack.push(ffdec_lib::graph::item_arena::alloc_current(int_value(2)));
    stack.push(ffdec_lib::graph::item_arena::alloc_current(int_value(2)));
    run(&ActionInitArray::new(), &mut stack, &mut output);
    assert_eq!(render(&**stack.peek_ref_rc().expect("array")), "[2,1]");
}

#[test]
fn swf5_translate_define_local_set_member_return() {
    let mut stack = TranslateStack::new(None);
    let mut output: Vec<ffdec_lib::graph::item_arena::ItemId> = Vec::new();
    stack.push(ffdec_lib::graph::item_arena::alloc_current(str_value("x")));
    stack.push(ffdec_lib::graph::item_arena::alloc_current(int_value(5)));
    run(&ActionDefineLocal::new(), &mut stack, &mut output);
    assert_eq!(render_at(&output, 0), "var x = 5");

    let mut stack = TranslateStack::new(None);
    let mut output: Vec<ffdec_lib::graph::item_arena::ItemId> = Vec::new();
    stack.push(ffdec_lib::graph::item_arena::alloc_current(str_value(
        "obj",
    )));
    stack.push(ffdec_lib::graph::item_arena::alloc_current(str_value(
        "field",
    )));
    stack.push(ffdec_lib::graph::item_arena::alloc_current(int_value(5)));
    run(&ActionSetMember::new(), &mut stack, &mut output);
    assert_eq!(render_at(&output, 0), "\"obj\".field = 5");

    let mut stack = TranslateStack::new(None);
    let mut output: Vec<ffdec_lib::graph::item_arena::ItemId> = Vec::new();
    stack.push(ffdec_lib::graph::item_arena::alloc_current(int_value(5)));
    run(&ActionReturn::new(), &mut stack, &mut output);
    assert_eq!(render_at(&output, 0), "return 5");
}

#[test]
fn swf5_translate_store_register_duplicate_swap() {
    let mut stack = TranslateStack::new(None);
    let mut output: Vec<ffdec_lib::graph::item_arena::ItemId> = Vec::new();
    stack.push(ffdec_lib::graph::item_arena::alloc_current(int_value(5)));
    let mut data = local_data();
    stack.set_connected_output(0, Vec::new(), None);
    ActionStoreRegister::new(1, "UTF-8").action_translate(
        &mut data,
        &mut stack,
        &mut output,
        0,
        "",
    );
    assert_eq!(
        render(&**stack.peek_ref_rc().expect("stored")),
        "var reg1 = 5"
    );
    assert!(data.variables.borrow().contains_key("__register1"));

    let mut stack = TranslateStack::new(None);
    let mut output: Vec<ffdec_lib::graph::item_arena::ItemId> = Vec::new();
    stack.push(ffdec_lib::graph::item_arena::alloc_current(str_value("x")));
    run(&ActionPushDuplicate::new(), &mut stack, &mut output);
    assert_eq!(stack.size(), 2);

    let mut stack = TranslateStack::new(None);
    let mut output: Vec<ffdec_lib::graph::item_arena::ItemId> = Vec::new();
    stack.push(ffdec_lib::graph::item_arena::alloc_current(str_value("a")));
    stack.push(ffdec_lib::graph::item_arena::alloc_current(str_value("b")));
    run(&ActionStackSwap::new(), &mut stack, &mut output);
    assert_eq!(
        render(&**stack.peek_ref_rc().expect("swapped top")),
        "\"a\""
    );
}

#[test]
fn swf5_translate_enumerate_and_misc() {
    let mut stack = TranslateStack::new(None);
    let mut output: Vec<ffdec_lib::graph::item_arena::ItemId> = Vec::new();
    stack.push(ffdec_lib::graph::item_arena::alloc_current(str_value(
        "obj",
    )));
    run(&ActionEnumerate::new(), &mut stack, &mut output);
    assert_eq!(render_at(&output, 0), "§§enumerate(obj)");
    assert_eq!(
        render(&**stack.peek_ref_rc().expect("enumerated")),
        "§§enumeration()"
    );

    let mut stack = TranslateStack::new(None);
    let mut output: Vec<ffdec_lib::graph::item_arena::ItemId> = Vec::new();
    stack.push(ffdec_lib::graph::item_arena::alloc_current(str_value(
        "Number",
    )));
    stack.push(ffdec_lib::graph::item_arena::alloc_current(int_value(5)));
    run(&ActionCastOp::new(), &mut stack, &mut output);
    assert_eq!(render(&**stack.peek_ref_rc().expect("cast")), "Number(5)");

    let mut stack = TranslateStack::new(None);
    let mut output: Vec<ffdec_lib::graph::item_arena::ItemId> = Vec::new();
    stack.push(ffdec_lib::graph::item_arena::alloc_current(str_value(
        "Sub",
    )));
    stack.push(ffdec_lib::graph::item_arena::alloc_current(str_value(
        "Base",
    )));
    run(&ActionExtends::new("UTF-8"), &mut stack, &mut output);
    assert_eq!(render_at(&output, 0), "\"Sub\" extends Base");
}

#[test]
fn flashlite_translate_fscommand2_strict() {
    let mut stack = TranslateStack::new(None);
    let mut output: Vec<ffdec_lib::graph::item_arena::ItemId> = Vec::new();
    stack.push(ffdec_lib::graph::item_arena::alloc_current(str_value("a")));
    stack.push(ffdec_lib::graph::item_arena::alloc_current(int_value(1)));
    run(&ActionFSCommand2::new("UTF-8"), &mut stack, &mut output);
    assert_eq!(
        render(&**stack.peek_ref_rc().expect("fscommand2")),
        "fscommand2(\"a\")"
    );

    let mut stack = TranslateStack::new(None);
    let mut output: Vec<ffdec_lib::graph::item_arena::ItemId> = Vec::new();
    run(&ActionStrictMode::new(1), &mut stack, &mut output);
    assert_eq!(render_at(&output, 0), "#strict");

    let mut stack = TranslateStack::new(None);
    let mut output: Vec<ffdec_lib::graph::item_arena::ItemId> = Vec::new();
    run(&ActionStrictMode::new(2), &mut stack, &mut output);
    assert!(output.is_empty());
}
