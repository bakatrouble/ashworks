// SPDX-License-Identifier: LGPL-3.0-or-later
//! Slice-6e-3h tests: `AVM2Graph.checkLoop`
//! enumeration recognition via the `check_loop_item`
//! hook dispatch.

use std::cell::RefCell;
use std::rc::Rc;

use ffdec_lib::flash::abc::avm2::avm2_code::Avm2Code;
use ffdec_lib::flash::abc::avm2::graph::avm2_graph::Avm2Graph;
use ffdec_lib::graph::graph::Graph;

use crate::avm2_property_fixture::make_abc;

#[test]
fn check_loop_enumeration_recognition() {
    use ffdec_lib::flash::abc::avm2::model::clauses::for_each_in_avm2_item::ForEachInAvm2Item;
    use ffdec_lib::flash::abc::avm2::model::has_next_avm2_item::HasNextAvm2Item;
    use ffdec_lib::flash::abc::avm2::model::local_reg_avm2_item::LocalRegAvm2Item;
    use ffdec_lib::flash::abc::avm2::model::next_value_avm2_item::NextValueAvm2Item;
    use ffdec_lib::flash::abc::avm2::model::set_local_avm2_item::SetLocalAvm2Item;
    use ffdec_lib::flash::abc::avm2_local_data::Avm2LocalData;
    use ffdec_lib::graph::graph::cmd_list::cmd_list_from;
    use ffdec_lib::graph::graph_target_item::GraphTargetItem;
    use ffdec_lib::graph::loop_::Loop;
    use ffdec_lib::graph::model::while_item::WhileItem;
    use ffdec_lib::graph::translate_stack::TranslateStack;

    fn local(reg: i32) -> Box<dyn GraphTargetItem> {
        Box::new(LocalRegAvm2Item::new(None, None, reg, None, None))
    }

    fn enumeration_while(next_obj_reg: i32) -> WhileItem {
        // while (hasNext(obj=reg0, index=reg1)) {
        //     reg2 = nextvalue(obj=regN, index=reg1); }
        let hn = HasNextAvm2Item::new(None, None, Some(local(1)), Some(local(0)));
        let next = NextValueAvm2Item::new(None, None, local(1), local(next_obj_reg));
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

    let hooks = Rc::new(Avm2Graph {
        code: Rc::new(RefCell::new(Avm2Code::new())),
        abc: Rc::new(make_abc()),
        body: None,
        swf_version: 10,
        abc_index: None,
    });
    let graph = Graph::new_with_hooks(None, None, Vec::new(), 0, hooks);
    let local_data = Avm2LocalData::new();
    let mut stack = TranslateStack::new(None);

    // Matching nextvalue: recognized as for-each-in,
    // first command consumed, var is the setlocal reg.
    let output = cmd_list_from(vec![local(0)]);
    let result = graph
        .check_loop_item(
            &output,
            &enumeration_while(0),
            &local_data,
            &[],
            &[],
            &mut stack,
        )
        .expect("loop item kept");
    let for_each = result
        .as_any()
        .downcast_ref::<ForEachInAvm2Item>()
        .expect("enumeration recognized as for-each-in");
    assert_eq!(
        for_each.commands.as_ref().map_or(usize::MAX, Vec::len),
        0,
        "direct enumeration assignment removed"
    );
    let object_reg = for_each
        .expression
        .object
        .as_any()
        .downcast_ref::<LocalRegAvm2Item>()
        .map(|item| item.reg_index);
    assert_eq!(object_reg, Some(2), "loop variable is the setlocal reg");

    // Mismatched collection: while item returned unchanged.
    let output = cmd_list_from(vec![local(0)]);
    let result = graph
        .check_loop_item(
            &output,
            &enumeration_while(9),
            &local_data,
            &[],
            &[],
            &mut stack,
        )
        .expect("loop item kept");
    assert!(
        result.as_any().downcast_ref::<WhileItem>().is_some(),
        "mismatched enumeration leaves the while item"
    );
}
