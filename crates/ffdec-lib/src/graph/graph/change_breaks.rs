// SPDX-License-Identifier: LGPL-3.0-or-later
//! Continue-to-break retargeting helper of `Graph`
//! (split of `Graph.java`): `changeContinueToBreak`.
//! (`propagateBreaks`/`changeBreakToBreak` moved to
//! the IR in step 5a, `ir::propagate_*`.)

use crate::graph::block::block_subs_mut;
use crate::graph::graph::Graph;
use crate::graph::graph_target_item::GraphTargetItem;
use crate::graph::item_arena::{ItemId, current_arena, ids_from_boxes, ids_to_boxes};
use crate::graph::model::break_item::BreakItem;
use crate::graph::model::continue_item::ContinueItem;
use crate::graph::model::switch_item::SwitchItem;

impl Graph {
    /// Changes continues to breaks in a block (Java
    /// `changeContinueToBreak(Block, ...)`).
    pub fn change_continue_to_break_block(
        blk: &mut Box<dyn GraphTargetItem>,
        continue_loop_id: i64,
        break_loop_id: i64,
        graph: &mut Graph,
    ) {
        let (arena, _unit_guard) = crate::graph::item_arena::ensure_unit();
        let id = arena.borrow_mut().alloc(blk.clone_box());
        Self::change_continue_to_break_block_ids(id, continue_loop_id, break_loop_id, graph);
        *blk = arena.borrow().take_or_clone(id);
    }

    pub(super) fn change_continue_to_break_block_ids(
        id: ItemId,
        continue_loop_id: i64,
        break_loop_id: i64,
        graph: &mut Graph,
    ) {
        let Some(arena) = current_arena() else {
            return;
        };
        let mut sub_lists: Vec<Vec<ItemId>> = {
            let mut arena = arena.borrow_mut();
            block_subs_mut(arena.get_mut(id)).map_or_else(Vec::new, |subs| {
                subs.iter().map(|s| (**s).clone()).collect()
            })
        };
        for sub in &mut sub_lists {
            Self::change_continue_to_break_ids(sub, continue_loop_id, break_loop_id, graph);
        }
        if !sub_lists.is_empty() {
            let mut arena = arena.borrow_mut();
            if let Some(subs) = block_subs_mut(arena.get_mut(id)) {
                for (dst, src) in subs.into_iter().zip(sub_lists) {
                    *dst = src;
                }
            }
        }
        let mut arena = arena.borrow_mut();
        if let Some(switch_item) = arena.get_mut(id).as_any_mut().downcast_mut::<SwitchItem>() {
            graph.fix_switch_end(switch_item);
        }
    }

    /// Changes continues to breaks in a list (Java
    /// `changeContinueToBreak(List, ...)`).
    pub fn change_continue_to_break(
        items: &mut Vec<Box<dyn GraphTargetItem>>,
        continue_loop_id: i64,
        break_loop_id: i64,
        graph: &mut Graph,
    ) {
        let (_unit, _unit_guard) = crate::graph::item_arena::ensure_unit();
        let mut ids = ids_from_boxes(std::mem::take(items));
        Self::change_continue_to_break_ids(&mut ids, continue_loop_id, break_loop_id, graph);
        *items = ids_to_boxes(&ids);
    }

    #[expect(clippy::needless_range_loop, reason = "index replacement mirrors Java")]
    pub(super) fn change_continue_to_break_ids(
        items: &mut [ItemId],
        continue_loop_id: i64,
        break_loop_id: i64,
        graph: &mut Graph,
    ) {
        let Some(arena) = current_arena() else {
            return;
        };
        for idx in 0..items.len() {
            let id = items[idx];
            if crate::graph::block::is_block_item(arena.borrow().get(id)) {
                Self::change_continue_to_break_block_ids(
                    id,
                    continue_loop_id,
                    break_loop_id,
                    graph,
                );
            }
            let cont_src = {
                let arena = arena.borrow();
                arena
                    .get(id)
                    .as_any()
                    .downcast_ref::<ContinueItem>()
                    .filter(|cont| cont.loop_id == continue_loop_id)
                    .map(|cont| (cont.get_src(), cont.get_line_start_item()))
            };
            if let Some((src, line_start)) = cont_src {
                let replacement = arena.borrow_mut().alloc(Box::new(BreakItem::new(
                    graph.dialect.clone(),
                    src,
                    line_start,
                    break_loop_id,
                )));
                items[idx] = replacement;
            }
        }
    }
}
