// SPDX-License-Identifier: LGPL-3.0-or-later
//! Continue-to-break retargeting helper of `Graph`
//! (split of `Graph.java`): `changeContinueToBreak`.
//! (`propagateBreaks`/`changeBreakToBreak` moved to
//! the IR in FLEX-282 step 5a, `ir::propagate_*`.)

use crate::graph::block::{block_subs_mut, is_block_item};
use crate::graph::graph::Graph;
use crate::graph::graph_target_item::GraphTargetItem;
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
        if let Some(subs) = block_subs_mut(blk) {
            for sub in subs {
                Self::change_continue_to_break(sub, continue_loop_id, break_loop_id, graph);
            }
        }
        if let Some(switch_item) = blk.as_any_mut().downcast_mut::<SwitchItem>() {
            graph.fix_switch_end(switch_item);
        }
    }

    /// Changes continues to breaks in a list (Java
    /// `changeContinueToBreak(List, ...)`).
    #[expect(clippy::needless_range_loop, reason = "index replacement mirrors Java")]
    pub fn change_continue_to_break(
        items: &mut [Box<dyn GraphTargetItem>],
        continue_loop_id: i64,
        break_loop_id: i64,
        graph: &mut Graph,
    ) {
        for idx in 0..items.len() {
            if is_block_item(items[idx].as_ref()) {
                Self::change_continue_to_break_block(
                    &mut items[idx],
                    continue_loop_id,
                    break_loop_id,
                    graph,
                );
            }
            let replacement = {
                let item = &items[idx];
                item.as_any()
                    .downcast_ref::<ContinueItem>()
                    .filter(|cont| cont.loop_id == continue_loop_id)
                    .map(|cont| {
                        Box::new(BreakItem::new(
                            graph.dialect.clone(),
                            cont.get_src(),
                            cont.get_line_start_item(),
                            break_loop_id,
                        )) as Box<dyn GraphTargetItem>
                    })
            };
            if let Some(replacement) = replacement {
                items[idx] = replacement;
            }
        }
    }
}
