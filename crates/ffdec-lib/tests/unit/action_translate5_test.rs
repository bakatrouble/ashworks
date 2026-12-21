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
    output: &mut Vec<Box<dyn GraphTargetItem>>,
) {
    let mut data = local_data();
    let taken = std::mem::take(output)
        .into_iter()
        .map(ffdec_lib::ir::node::Node::from_legacy)
        .collect();
    stack.set_connected_output(0, taken, None);
    action.action_translate(&mut data, stack, output, 0, "");
    let mut all = stack.take_connected_output().unwrap_or_default();
    all.extend(
        std::mem::take(output)
            .into_iter()
            .map(ffdec_lib::ir::node::Node::from_legacy),
    );
    all.append(&mut stack.output_queue);
    *output = all
        .into_iter()
        .map(ffdec_lib::ir::node::Node::into_legacy)
        .collect();
}

#[test]
fn swf5_translate_add2_getmember_greater() {
    let mut stack = TranslateStack::new(None);
    let mut output: Vec<Box<dyn GraphTargetItem>> = Vec::new();
    stack.push(int_value(1));
    stack.push(int_value(2));
    run(&ActionAdd2::new(), &mut stack, &mut output);
    assert_eq!(render(&**stack.peek_ref_rc().expect("sum")), "1 + 2");

    let mut stack = TranslateStack::new(None);
    stack.push(str_value("obj"));
    stack.push(str_value("field"));
    run(&ActionGetMember::new(), &mut stack, &mut output);
    assert_eq!(
        render(&**stack.peek_ref_rc().expect("member")),
        "\"obj\".field"
    );

    let mut stack = TranslateStack::new(None);
    stack.push(int_value(1));
    stack.push(int_value(2));
    run(&ActionGreater::new(), &mut stack, &mut output);
    assert_eq!(render(&**stack.peek_ref_rc().expect("gt")), "1 > 2");
}

#[test]
fn swf5_translate_calls_and_init() {
    let mut stack = TranslateStack::new(None);
    let mut output: Vec<Box<dyn GraphTargetItem>> = Vec::new();
    // args pushed 1, 2 then count, then name on top.
    stack.push(int_value(1));
    stack.push(int_value(2));
    stack.push(int_value(2));
    stack.push(str_value("f"));
    run(&ActionCallFunction::new(), &mut stack, &mut output);
    assert_eq!(render(&**stack.peek_ref_rc().expect("call")), "f(2,1)");

    let mut stack = TranslateStack::new(None);
    stack.push(int_value(0));
    stack.push(str_value("obj"));
    stack.push(str_value("__get__field"));
    run(&ActionCallMethod::new(), &mut stack, &mut output);
    let top = stack.peek_ref_rc().expect("getter member");
    assert!(
        top.as_any()
            .downcast_ref::<GetMemberActionItem>()
            .is_some_and(|gm| gm.is_getter)
    );
    assert_eq!(render(&**top), "\"obj\".field");

    let mut stack = TranslateStack::new(None);
    stack.push(int_value(1));
    stack.push(int_value(2));
    stack.push(int_value(2));
    run(&ActionInitArray::new(), &mut stack, &mut output);
    assert_eq!(render(&**stack.peek_ref_rc().expect("array")), "[2,1]");
}

#[test]
fn swf5_translate_define_local_set_member_return() {
    let mut stack = TranslateStack::new(None);
    let mut output: Vec<Box<dyn GraphTargetItem>> = Vec::new();
    stack.push(str_value("x"));
    stack.push(int_value(5));
    run(&ActionDefineLocal::new(), &mut stack, &mut output);
    assert_eq!(render(output[0].as_ref()), "var x = 5");

    let mut stack = TranslateStack::new(None);
    let mut output: Vec<Box<dyn GraphTargetItem>> = Vec::new();
    stack.push(str_value("obj"));
    stack.push(str_value("field"));
    stack.push(int_value(5));
    run(&ActionSetMember::new(), &mut stack, &mut output);
    assert_eq!(render(output[0].as_ref()), "\"obj\".field = 5");

    let mut stack = TranslateStack::new(None);
    let mut output: Vec<Box<dyn GraphTargetItem>> = Vec::new();
    stack.push(int_value(5));
    run(&ActionReturn::new(), &mut stack, &mut output);
    assert_eq!(render(output[0].as_ref()), "return 5");
}

#[test]
fn swf5_translate_store_register_duplicate_swap() {
    let mut stack = TranslateStack::new(None);
    let mut output: Vec<Box<dyn GraphTargetItem>> = Vec::new();
    stack.push(int_value(5));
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
    let mut output: Vec<Box<dyn GraphTargetItem>> = Vec::new();
    stack.push(str_value("x"));
    run(&ActionPushDuplicate::new(), &mut stack, &mut output);
    assert_eq!(stack.size(), 2);

    let mut stack = TranslateStack::new(None);
    let mut output: Vec<Box<dyn GraphTargetItem>> = Vec::new();
    stack.push(str_value("a"));
    stack.push(str_value("b"));
    run(&ActionStackSwap::new(), &mut stack, &mut output);
    assert_eq!(
        render(&**stack.peek_ref_rc().expect("swapped top")),
        "\"a\""
    );
}

#[test]
fn swf5_translate_enumerate_and_misc() {
    let mut stack = TranslateStack::new(None);
    let mut output: Vec<Box<dyn GraphTargetItem>> = Vec::new();
    stack.push(str_value("obj"));
    run(&ActionEnumerate::new(), &mut stack, &mut output);
    assert_eq!(render(output[0].as_ref()), "§§enumerate(obj)");
    assert_eq!(
        render(&**stack.peek_ref_rc().expect("enumerated")),
        "§§enumeration()"
    );

    let mut stack = TranslateStack::new(None);
    let mut output: Vec<Box<dyn GraphTargetItem>> = Vec::new();
    stack.push(str_value("Number"));
    stack.push(int_value(5));
    run(&ActionCastOp::new(), &mut stack, &mut output);
    assert_eq!(render(&**stack.peek_ref_rc().expect("cast")), "Number(5)");

    let mut stack = TranslateStack::new(None);
    let mut output: Vec<Box<dyn GraphTargetItem>> = Vec::new();
    stack.push(str_value("Sub"));
    stack.push(str_value("Base"));
    run(&ActionExtends::new("UTF-8"), &mut stack, &mut output);
    assert_eq!(render(output[0].as_ref()), "\"Sub\" extends Base");
}

#[test]
fn flashlite_translate_fscommand2_strict() {
    let mut stack = TranslateStack::new(None);
    let mut output: Vec<Box<dyn GraphTargetItem>> = Vec::new();
    stack.push(str_value("a"));
    stack.push(int_value(1));
    run(&ActionFSCommand2::new("UTF-8"), &mut stack, &mut output);
    assert_eq!(
        render(&**stack.peek_ref_rc().expect("fscommand2")),
        "fscommand2(\"a\")"
    );

    let mut stack = TranslateStack::new(None);
    let mut output: Vec<Box<dyn GraphTargetItem>> = Vec::new();
    run(&ActionStrictMode::new(1), &mut stack, &mut output);
    assert_eq!(render(output[0].as_ref()), "#strict");

    let mut stack = TranslateStack::new(None);
    let mut output: Vec<Box<dyn GraphTargetItem>> = Vec::new();
    run(&ActionStrictMode::new(2), &mut stack, &mut output);
    assert!(output.is_empty());
}
