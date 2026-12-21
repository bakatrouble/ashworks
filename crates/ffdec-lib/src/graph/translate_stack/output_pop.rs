// SPDX-License-Identifier: LGPL-3.0-or-later
//! `popFromOutput` over IR storage nodes (split of
//! `translate_stack::output`; storage flip).
//! Classification matches [`NodeKind`], not repeated
//! `dyn GraphTargetItem` downcasts.

use crate::graph::graph_target_item::GraphTargetItem;
use crate::graph::model::duplicate_item::DuplicateItem;
use crate::graph::model::duplicate_source_item::DuplicateSourceItem;
use crate::graph::model::has_temp_index::HasTempIndex;
use crate::graph::model::push_item::PushItem;
use crate::graph::model::set_temporary_item::SetTemporaryItem;
use crate::graph::model::temporary_item::TemporaryItem;
use crate::graph::translate_stack::TranslateStack;
use crate::ir::node::{Node, NodeKind};

impl TranslateStack {
    /// Java private `popFromOutput(List, int)` (`is_connected`
    /// mirrors Java `output == connectedOutput`).
    pub(crate) fn pop_from_output_inner(
        &mut self,
        output: &mut Vec<Node>,
        start: usize,
        is_connected: bool,
    ) -> Option<crate::graph::item_arena::ItemId> {
        let mut i = output.len();
        while i > start {
            i -= 1;
            let item = &output[i];
            if item.kind() != NodeKind::Push {
                if item.is_block() {
                    return None;
                }
                continue;
            }
            let Some(push) = item.as_any().downcast_ref::<PushItem>() else {
                continue;
            };
            let Some(value_id) = push.value() else {
                continue;
            };
            let value_rc = crate::graph::unit_arena::must_rc(value_id);
            let value = &**value_rc;
            if let Some(set_temp) = value.as_any().downcast_ref::<SetTemporaryItem>() {
                let temp_index = set_temp.get_temp_index();
                output[i] = Node::from_legacy(crate::graph::item_arena::clone_id(value_id));
                return Some(crate::graph::item_arena::alloc_current(Box::new(
                    TemporaryItem::new(
                        value.base().dialect.clone(),
                        value.get_src(),
                        value.get_line_start_item(),
                        value_id,
                        temp_index,
                    ),
                )));
            }
            if let Some(dup) = value.as_any().downcast_ref::<DuplicateItem>() {
                let temp_index = dup.get_temp_index();
                output.remove(i);
                return Some(crate::graph::item_arena::alloc_current(Box::new(
                    TemporaryItem::new(
                        value.base().dialect.clone(),
                        value.get_src(),
                        value.get_line_start_item(),
                        value_id,
                        temp_index,
                    ),
                )));
            }
            let simple = value.is_simple_value();
            let passthrough = value
                .as_any()
                .downcast_ref::<DuplicateSourceItem>()
                .is_some()
                || value.as_any().downcast_ref::<TemporaryItem>().is_some()
                || simple;
            if passthrough {
                output.remove(i);
                return Some(value_id);
            }
            let Some(local_data) = &self.local_data else {
                output.remove(i);
                return Some(value_id);
            };
            let temp = if let Ok(borrowed) = local_data.try_borrow() {
                let temp = borrowed.max_temp_index().get_val() + 1;
                borrowed.max_temp_index().set_val(temp);
                self.fallback_temp_index = temp;
                temp
            } else {
                self.fallback_temp_index += 1;
                self.fallback_temp_index
            };
            output[i] = Node::from_legacy(Box::new(SetTemporaryItem::new(
                value.base().dialect.clone(),
                value.get_src(),
                value.get_line_start_item(),
                crate::graph::item_arena::alloc_current(crate::graph::item_arena::clone_id(
                    value_id,
                )),
                temp,
                "push".to_string(),
                1,
            )));
            return Some(crate::graph::item_arena::alloc_current(Box::new(
                TemporaryItem::new(
                    value.base().dialect.clone(),
                    value.get_src(),
                    value.get_line_start_item(),
                    value_id,
                    temp,
                ),
            )));
        }
        if is_connected && let Some((mut preceding, preceding_start)) = self.preceding_output.take()
        {
            let value = self.pop_from_output_inner(&mut preceding, preceding_start, false);
            self.preceding_output = Some((preceding, preceding_start));
            return value;
        }
        None
    }

    /// Java `popFromOutput` over the instruction `output`
    /// scratch list (flip seam: `finishBlock(output)` drains
    /// into the scratch list while `pop()` recovery scans the
    /// connected list; Java aliases the two lists, so a pop
    /// that underflows the connected list retries the scratch
    /// list the drain actually wrote).
    pub(crate) fn pop_from_output_boxes(
        &mut self,
        output: &mut Vec<crate::graph::item_arena::ItemId>,
    ) -> Option<crate::graph::item_arena::ItemId> {
        let mut nodes: Vec<Node> = crate::graph::item_arena::ids_to_boxes(&std::mem::take(output))
            .into_iter()
            .map(Node::from_legacy)
            .collect();
        let value = self.pop_from_output_inner(&mut nodes, 0, false);
        *output = crate::graph::item_arena::ids_from_boxes(
            nodes.into_iter().map(Node::into_legacy).collect(),
        );
        value
    }

    /// Java `moveToStack(List)` over IR storage nodes.
    pub(crate) fn move_nodes_to_stack(&mut self, output: &mut Vec<Node>) {
        if !self.items.is_empty() {
            return;
        }
        let mut start = output.len();
        while start > 0 && output[start - 1].kind() == NodeKind::Push {
            start -= 1;
        }
        // Drain the trailing segment in one pass (the
        // per-element `remove(start)` shifts are
        // quadratic on long straight-line parts) and
        // share the value `Rc` instead of deep-cloning.
        let segment: Vec<Node> = output.drain(start..).collect();
        for node in segment {
            if let Some(push_item) = node.legacy().as_any().downcast_ref::<PushItem>()
                && let Some(value_rc) = push_item
                    .base()
                    .value
                    .and_then(crate::graph::item_arena::item_rc)
                    .clone()
            {
                self.push(crate::graph::item_arena::alloc_current(Box::new(
                    crate::graph::model::shared_item::SharedItem::new(std::rc::Rc::from(
                        value_rc.clone_box(),
                    )),
                )));
            }
        }
    }
}
