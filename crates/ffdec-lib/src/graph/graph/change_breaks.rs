// SPDX-License-Identifier: LGPL-3.0-or-later
//! Continue-to-break retargeting helper of `Graph`
//! (split of `Graph.java`): `changeContinueToBreak`.
//! (`propagateBreaks`/`changeBreakToBreak` moved to
//! the IR in step 5a, `ir::propagate_*`.)

use crate::graph::block::is_block_item;
use crate::graph::block::with_block_subs_mut;
use crate::graph::graph::GraphContext;
use crate::graph::graph_target_item::GraphTargetItem;
use crate::graph::item_arena::ensure_unit;
use crate::graph::item_arena::{ItemId, current_arena};
use crate::graph::model::break_item::BreakItem;
use crate::graph::model::continue_item::ContinueItem;
use crate::graph::model::switch_item::SwitchItem;

impl GraphContext {
    /// Changes continues to breaks in a block (Java
    /// `changeContinueToBreak(Block, ...)`).
    pub fn change_continue_to_break_block(
        blk: ItemId,
        continue_loop_id: i64,
        break_loop_id: i64,
        graph: &mut GraphContext,
    ) {
        let (_unit, _unit_guard) = ensure_unit();
        Self::change_continue_to_break_block_ids(blk, continue_loop_id, break_loop_id, graph);
    }

    pub(super) fn change_continue_to_break_block_ids(
        id: ItemId,
        continue_loop_id: i64,
        break_loop_id: i64,
        graph: &mut GraphContext,
    ) {
        let Some(arena) = current_arena() else {
            return;
        };
        let mut sub_lists: Vec<Vec<ItemId>> = {
            let mut arena = arena.borrow_mut();
            with_block_subs_mut(arena.get_mut(id), |subs| {
                subs.iter().map(|s| (**s).clone()).collect()
            })
            .unwrap_or_default()
        };
        for sub in &mut sub_lists {
            Self::change_continue_to_break_ids(sub, continue_loop_id, break_loop_id, graph);
        }
        if !sub_lists.is_empty() {
            let mut arena = arena.borrow_mut();
            with_block_subs_mut(arena.get_mut(id), |subs| {
                for (dst, src) in subs.iter_mut().zip(sub_lists) {
                    **dst = src;
                }
            });
        }
        let mut arena = arena.borrow_mut();
        if let Some(switch_item) = arena.get_mut(id).as_any_mut().downcast_mut::<SwitchItem>() {
            graph.fix_switch_end(switch_item);
        }
    }

    /// Changes continues to breaks in a list (Java
    /// `changeContinueToBreak(List, ...)`).
    pub fn change_continue_to_break(
        items: &mut [ItemId],
        continue_loop_id: i64,
        break_loop_id: i64,
        graph: &mut GraphContext,
    ) {
        let (_unit, _unit_guard) = ensure_unit();
        Self::change_continue_to_break_ids(items, continue_loop_id, break_loop_id, graph);
    }

    #[expect(clippy::needless_range_loop, reason = "index replacement mirrors Java")]
    pub(super) fn change_continue_to_break_ids(
        items: &mut [ItemId],
        continue_loop_id: i64,
        break_loop_id: i64,
        graph: &mut GraphContext,
    ) {
        let Some(arena) = current_arena() else {
            return;
        };
        for idx in 0..items.len() {
            let id = items[idx];
            if is_block_item(id) {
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
