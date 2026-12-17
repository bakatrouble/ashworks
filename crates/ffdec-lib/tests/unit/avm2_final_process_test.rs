// SPDX-License-Identifier: LGPL-3.0-or-later
//! Slice-6e-3j tests: `AVM2Graph.finalProcess`
//! segments (enumeration re-check, switch merge,
//! level-0 trims, HasNext-if conversion, setlocal
//! fold into return).

use std::cell::RefCell;
use std::rc::Rc;

use ffdec_lib::flash::abc::avm2::avm2_code::Avm2Code;
use ffdec_lib::flash::abc::avm2::graph::avm2_graph::Avm2Graph;
use ffdec_lib::flash::abc::avm2::model::clauses::for_each_in_avm2_item::ForEachInAvm2Item;
use ffdec_lib::flash::abc::avm2::model::has_next_avm2_item::HasNextAvm2Item;
use ffdec_lib::flash::abc::avm2::model::integer_value_avm2_item::IntegerValueAvm2Item;
use ffdec_lib::flash::abc::avm2::model::local_reg_avm2_item::LocalRegAvm2Item;
use ffdec_lib::flash::abc::avm2::model::next_value_avm2_item::NextValueAvm2Item;
use ffdec_lib::flash::abc::avm2::model::return_value_avm2_item::ReturnValueAvm2Item;
use ffdec_lib::flash::abc::avm2::model::return_void_avm2_item::ReturnVoidAvm2Item;
use ffdec_lib::flash::abc::avm2::model::set_local_avm2_item::SetLocalAvm2Item;
use ffdec_lib::flash::final_process_local_data::FinalProcessLocalData;
use ffdec_lib::graph::graph::Graph;
use ffdec_lib::graph::graph_target_item::GraphTargetItem;
use ffdec_lib::graph::loop_::Loop;
use ffdec_lib::graph::model::break_item::BreakItem;
use ffdec_lib::graph::model::default_item::DefaultItem;
use ffdec_lib::graph::model::if_item::IfItem;
use ffdec_lib::graph::model::integer_value_item::IntegerValueItem;
use ffdec_lib::graph::model::pop_item::PopItem;
use ffdec_lib::graph::model::push_item::PushItem;
use ffdec_lib::graph::model::switch_item::SwitchItem;
use ffdec_lib::graph::model::while_item::WhileItem;

use crate::avm2_property_fixture::make_abc;

fn local(reg: i32) -> Box<dyn GraphTargetItem> {
    Box::new(LocalRegAvm2Item::new(None, None, reg, None, None))
}

fn graph() -> Graph {
    let hooks = Rc::new(Avm2Graph {
        code: Rc::new(RefCell::new(Avm2Code::new())),
        abc: Rc::new(make_abc()),
        body: None,
        swf_version: 10,
        abc_index: None,
    });
    Graph::new_with_hooks(None, None, Vec::new(), 0, hooks)
}

fn enumeration_while() -> WhileItem {
    let hn = HasNextAvm2Item::new(None, None, Some(local(1)), Some(local(0)));
    let next = NextValueAvm2Item::new(None, None, local(1), local(0));
    let set_local = SetLocalAvm2Item::new(None, None, 2, Some(Box::new(next)), None);
    WhileItem::new(
        None,
        None,
        None,
        Loop::new(1, None, None),
        Some(vec![Box::new(hn)]),
        Some(vec![Box::new(set_local)]),
    )
}

#[test]
fn final_process_enumeration_recheck() {
    let mut graph = graph();
    let mut list: Vec<Box<dyn GraphTargetItem>> = vec![Box::new(enumeration_while())];
    let mut data = FinalProcessLocalData::new(Vec::new());
    graph.final_process(None, &mut list, 1, &mut data, None);
    assert_eq!(list.len(), 1);
    assert!(
        list[0]
            .as_any()
            .downcast_ref::<ForEachInAvm2Item>()
            .is_some(),
        "while recognized as for-each-in during finalProcess"
    );
}

#[test]
fn final_process_level0_returnvoid_trim() {
    let mut graph = graph();
    let mut list: Vec<Box<dyn GraphTargetItem>> =
        vec![local(1), Box::new(ReturnVoidAvm2Item::new(None, None))];
    let mut data = FinalProcessLocalData::new(Vec::new());
    graph.final_process(None, &mut list, 0, &mut data, None);
    assert!(
        list.iter()
            .all(|item| item.as_any().downcast_ref::<ReturnVoidAvm2Item>().is_none()),
        "trailing returnvoid trimmed at level 0"
    );
}

#[test]
fn final_process_has_next_if_conversion() {
    let mut graph = graph();
    let hn = HasNextAvm2Item::new(None, None, Some(local(1)), Some(local(0)));
    let next = NextValueAvm2Item::new(None, None, local(1), local(0));
    let set_local = SetLocalAvm2Item::new(None, None, 2, Some(Box::new(next)), None);
    let if_item = IfItem::new(
        None,
        None,
        None,
        Box::new(hn),
        vec![Box::new(set_local)],
        vec![local(9)],
    );
    let mut list: Vec<Box<dyn GraphTargetItem>> = vec![Box::new(if_item)];
    let mut data = FinalProcessLocalData::new(Vec::new());
    graph.final_process(None, &mut list, 1, &mut data, None);
    assert!(
        list.iter()
            .any(|item| item.as_any().downcast_ref::<ForEachInAvm2Item>().is_some()),
        "hasNext-if converted to for-each-in"
    );
    assert!(
        list.iter().any(|item| item
            .as_any()
            .downcast_ref::<LocalRegAvm2Item>()
            .is_some_and(|local| local.reg_index == 9)),
        "on-false body spliced after the loop"
    );
}

#[test]
fn final_process_setlocal_fold_into_return() {
    let mut graph = graph();
    let set_local = SetLocalAvm2Item::new(None, None, 2, Some(local(0)), None);
    let ret = ReturnValueAvm2Item::new(None, None, Some(local(2)));
    let mut list: Vec<Box<dyn GraphTargetItem>> = vec![Box::new(set_local), Box::new(ret)];
    let mut data = FinalProcessLocalData::new(Vec::new());
    graph.final_process(None, &mut list, 1, &mut data, None);
    assert_eq!(list.len(), 1, "setlocal folded away");
    let ret = list[0]
        .as_any()
        .downcast_ref::<ReturnValueAvm2Item>()
        .expect("return kept");
    let value_reg = ret
        .get_value()
        .and_then(|value| value.as_any().downcast_ref::<LocalRegAvm2Item>())
        .map(|local| local.reg_index);
    assert_eq!(
        value_reg,
        Some(0),
        "return value replaced by setlocal value"
    );
}

fn int_item(value: i32) -> Box<dyn GraphTargetItem> {
    Box::new(IntegerValueItem::new(None, None, None, value))
}

fn stub_body(pushed: i32, loop_id: i64) -> Vec<Box<dyn GraphTargetItem>> {
    vec![
        Box::new(PushItem::new(int_item(pushed))),
        Box::new(BreakItem::new(None, None, None, loop_id)),
    ]
}

#[test]
fn final_process_switch_merge() {
    let mut graph = graph();
    let prev = SwitchItem::new(
        None,
        None,
        None,
        Loop::new(7, None, None),
        local(0),
        vec![
            Box::new(IntegerValueAvm2Item::new(None, None, 11)),
            Box::new(DefaultItem::new(None)),
        ],
        vec![stub_body(1, 7), stub_body(2, 7)],
        vec![0, 1],
    );
    let this = SwitchItem::new(
        None,
        None,
        None,
        Loop::new(8, None, None),
        Box::new(PopItem::new(None, None, None)),
        vec![int_item(1), Box::new(DefaultItem::new(None))],
        vec![vec![local(5)], vec![local(6)]],
        vec![0, 1],
    );
    let mut list: Vec<Box<dyn GraphTargetItem>> = vec![Box::new(prev), Box::new(this)];
    let mut data = FinalProcessLocalData::new(Vec::new());
    graph.final_process(None, &mut list, 1, &mut data, None);
    let switches: Vec<&SwitchItem> = list
        .iter()
        .filter_map(|item| item.as_any().downcast_ref::<SwitchItem>())
        .collect();
    assert_eq!(switches.len(), 1, "adjacent switches merged into one");
    let merged_value = switches[0].case_values.first().and_then(|value| {
        value
            .as_any()
            .downcast_ref::<IntegerValueAvm2Item>()
            .map(|item| item.value)
    });
    assert_eq!(
        merged_value,
        Some(11),
        "case value replaced by the prev switch expression"
    );
}
