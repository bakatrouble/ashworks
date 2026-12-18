// SPDX-License-Identifier: LGPL-3.0-or-later
//! Loop-item write-back helpers of `handleLoop` (split of
//! `Graph.java`).

use crate::graph::graph::Graph;
use crate::graph::graph_target_item::GraphTargetItem;
use crate::graph::model::universal_loop_item::UniversalLoopItem;
use crate::ir::node::Node;

impl Graph {
    pub(crate) fn put_back_loop_item(
        ret: &crate::graph::graph::cmd_list::CmdList,
        index: usize,
        loop_item: Option<&dyn GraphTargetItem>,
    ) {
        if let Some(item) = loop_item {
            ret.borrow_mut()
                .add_at(index, Node::from_legacy(item.clone_box()));
        }
    }

    pub(crate) fn write_back_commands(
        ret: &crate::graph::graph::cmd_list::CmdList,
        commands: Vec<Box<dyn GraphTargetItem>>,
    ) {
        let mut borrowed = ret.borrow_mut();
        let Some(index) = borrowed
            .items()
            .iter()
            .rposition(|item| item.as_any().downcast_ref::<UniversalLoopItem>().is_some())
        else {
            return;
        };
        let mut boxed = borrowed.remove_at(index);
        if let Some(universal) = boxed.as_any_mut().downcast_mut::<UniversalLoopItem>() {
            universal.set_commands(commands);
        }
        borrowed.add_at(index, boxed);
    }
}

/// Whether an item is a logical-op item (Java `instanceof
/// LogicalOpItem`; concrete implementors enumerated).
pub(crate) fn is_logical_op_item(item: &dyn GraphTargetItem) -> bool {
    use std::any::TypeId;

    use crate::graph::model::and_item::AndItem;
    use crate::graph::model::false_item::FalseItem;
    use crate::graph::model::not_item::NotItem;
    use crate::graph::model::or_item::OrItem;
    use crate::graph::model::true_item::TrueItem;

    let type_id = item.as_any().type_id();
    type_id == TypeId::of::<TrueItem>()
        || type_id == TypeId::of::<FalseItem>()
        || type_id == TypeId::of::<NotItem>()
        || type_id == TypeId::of::<AndItem>()
        || type_id == TypeId::of::<OrItem>()
}
