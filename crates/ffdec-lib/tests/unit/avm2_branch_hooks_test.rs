// SPDX-License-Identifier: LGPL-3.0-or-later
//! Slice-6e-3k tests: `AVM2Graph` branch-command,
//! if-expression and ternar hooks.

use std::cell::RefCell;
use std::rc::Rc;

use ffdec_lib::flash::abc::avm2::avm2_code::Avm2Code;
use ffdec_lib::flash::abc::avm2::graph::avm2_graph::Avm2Graph;
use ffdec_lib::flash::abc::avm2::model::get_property_avm2_item::GetPropertyAvm2Item;
use ffdec_lib::flash::abc::avm2::model::local_reg_avm2_item::LocalRegAvm2Item;
use ffdec_lib::flash::abc::avm2::model::new_function_avm2_item::NewFunctionAvm2Item;
use ffdec_lib::flash::abc::avm2::model::null_avm2_item::NullAvm2Item;
use ffdec_lib::flash::abc::avm2::model::null_coalesce_avm2_item::NullCoalesceAvm2Item;
use ffdec_lib::flash::abc::avm2::model::operations::eq_avm2_item::EqAvm2Item;
use ffdec_lib::flash::abc::avm2::model::operations::neq_avm2_item::NeqAvm2Item;
use ffdec_lib::flash::abc::avm2::model::set_local_avm2_item::SetLocalAvm2Item;
use ffdec_lib::flash::base_local_data::BaseLocalDataBase;
use ffdec_lib::graph::graph::Graph;
use ffdec_lib::graph::graph::cmd_list::cmd_list_new;
use ffdec_lib::graph::graph_target_item::GraphTargetItem;
use ffdec_lib::graph::model::ternar_op_item::TernarOpItem;
use ffdec_lib::graph::translate_stack::TranslateStack;

use crate::avm2_property_fixture::make_abc;

fn local(reg: i32) -> Box<dyn GraphTargetItem> {
    Box::new(LocalRegAvm2Item::new(None, None, reg, None, None))
}

fn graph_with_version(swf_version: i32) -> Graph {
    let hooks = Rc::new(Avm2Graph {
        code: Rc::new(RefCell::new(Avm2Code::new())),
        abc: Rc::new(make_abc()),
        body: None,
        swf_version,
        abc_index: None,
    });
    Graph::new_with_hooks(None, None, Vec::new(), 0, hooks)
}

fn new_function_item() -> Box<dyn GraphTargetItem> {
    Box::new(NewFunctionAvm2Item::new(
        None,
        None,
        String::new(),
        String::new(),
        false,
        0,
        0,
        Rc::new(make_abc()),
        0,
        None,
    ))
}

#[test]
fn make_all_commands_strips_new_function() {
    let graph = graph_with_version(10);
    let mut stack = TranslateStack::new(None);
    stack.set_connected_output(0, Vec::new(), None);
    stack.push(new_function_item());
    stack.push(local(1));
    let mut commands: Vec<Box<dyn GraphTargetItem>> = Vec::new();
    graph.make_all_commands(&mut commands, &mut stack);
    assert!(
        commands.iter().all(|item| item
            .as_any()
            .downcast_ref::<NewFunctionAvm2Item>()
            .is_none()),
        "newfunction stack item stripped before the base move"
    );
    assert!(!commands.is_empty(), "remaining stack items moved");
}

#[test]
fn make_all_branch_commands_keeps_new_function_for_ternar() {
    let graph = graph_with_version(10);
    let mut stack = TranslateStack::new(None);
    stack.set_connected_output(0, Vec::new(), None);
    stack.push(new_function_item());
    let list = cmd_list_new();
    graph.make_all_branch_commands_cmd(&list, &mut stack, true);
    let has_new_function = list.borrow().items().iter().any(|item| {
        item.as_any()
            .downcast_ref::<NewFunctionAvm2Item>()
            .is_some()
            || item.base().value.as_deref().is_some_and(|value| {
                value
                    .as_any()
                    .downcast_ref::<NewFunctionAvm2Item>()
                    .is_some()
            })
    });
    assert!(has_new_function, "ternar candidates keep new-functions");
}

#[test]
fn get_if_expression_dup_setlocal() {
    let graph = graph_with_version(10);
    let mut stack = TranslateStack::new(None);
    stack.push(local(0));
    let mut set_local = SetLocalAvm2Item::new(None, None, 2, Some(local(5)), None);
    set_local.directly_caused_by_dup = true;
    stack.set_mark("firstSetLocal", Box::new(set_local));
    let mut output: Vec<ffdec_lib::ir::node::Node> = Vec::new();
    let result = graph.get_if_expression(&BaseLocalDataBase::new(), &mut stack, &mut output);
    let result_reg = result.and_then(|item| {
        item.as_any()
            .downcast_ref::<LocalRegAvm2Item>()
            .map(|local| local.reg_index)
    });
    assert_eq!(result_reg, Some(0), "popped result is the stack top");
    assert_eq!(output.len(), 1, "dup setlocal clone appended to output");
    let hidden = stack
        .get_mark("firstSetLocal")
        .and_then(|mark| mark.as_any().downcast_ref::<SetLocalAvm2Item>())
        .is_some_and(|set_local| set_local.hide_value);
    assert!(hidden, "marked setlocal value hidden");
}

fn get_property(object_reg: i32) -> Box<dyn GraphTargetItem> {
    Box::new(GetPropertyAvm2Item::new(
        None,
        None,
        local(object_reg),
        local(3),
        None,
        None,
        false,
    ))
}

#[test]
fn handle_ternar_eq_null_folds_property() {
    let ternar = |version_graph: &Graph| {
        let eq = EqAvm2Item::new(
            None,
            None,
            local(0),
            Box::new(NullAvm2Item::new(None, None)),
        );
        let ternar = TernarOpItem::new(None, None, None, Box::new(eq), local(1), get_property(0));
        version_graph.handle_ternar(ternar)
    };
    let old = ternar(&graph_with_version(10));
    assert!(
        old.as_any().downcast_ref::<TernarOpItem>().is_some(),
        "swf < 50 keeps the ternar"
    );
    let folded = ternar(&graph_with_version(50));
    let gp = folded
        .as_any()
        .downcast_ref::<GetPropertyAvm2Item>()
        .expect("eq-null folds to the property access");
    assert!(gp.null_condition, "property access marked null-conditioned");
}

#[test]
fn handle_ternar_neq_null_folds_null_coalesce() {
    let graph = graph_with_version(50);
    let neq = NeqAvm2Item::new(
        None,
        None,
        local(0),
        Box::new(NullAvm2Item::new(None, None)),
    );
    let ternar = TernarOpItem::new(None, None, None, Box::new(neq), local(0), local(1));
    let folded = graph.handle_ternar(ternar);
    assert!(
        folded
            .as_any()
            .downcast_ref::<NullCoalesceAvm2Item>()
            .is_some(),
        "neq-null folds to null-coalesce"
    );
}
