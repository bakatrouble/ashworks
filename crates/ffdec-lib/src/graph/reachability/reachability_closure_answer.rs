// SPDX-License-Identifier: LGPL-3.0-or-later
//! Closure query answers of `Graph` (split of
//! `reachability_closure.rs`): memoized `checkPart`
//! expansion and bit answers over built layers.

use crate::graph::GraphContext;
use crate::graph::base_local_data::BaseLocalData;
use crate::graph::graph_part::GraphPartRef;
use crate::graph::reachability::reachability_cache::{ClosureData, ExpandMemo, GraphPartBitSet};
use crate::graph::reachability::reachability_closure::Expand;
use crate::graph::reachability::reachability_closure::expand_part_closure;
use crate::graph::reachability::reachability_closure_dp::graph_part_ptr;

fn expand_memoized(
    graph: &GraphContext,
    local_data: &dyn BaseLocalData,
    closure: &ClosureData,
    part: &GraphPartRef,
) -> ExpandMemo {
    let raw_ptr = graph_part_ptr(part);
    if let Some(memo) = closure.expand_memo.borrow().get(&raw_ptr) {
        return *memo;
    }
    let memo = match expand_part_closure(graph, local_data, part) {
        Expand::Dead => ExpandMemo::Dead,
        Expand::Effective(effective) => ExpandMemo::Effective(graph_part_ptr(&effective)),
        Expand::Substituted => ExpandMemo::Substituted,
    };
    closure.expand_memo.borrow_mut().insert(raw_ptr, memo);
    memo
}

pub(crate) fn closure_answer(
    graph: &GraphContext,
    local_data: &dyn BaseLocalData,
    closure: &ClosureData,
    from: &GraphPartRef,
    first_can_be_loop_continue: bool,
    part_index: usize,
) -> Option<bool> {
    match expand_memoized(graph, local_data, closure, from) {
        ExpandMemo::Dead => Some(false),
        ExpandMemo::Substituted => None,
        ExpandMemo::Effective(ptr) => {
            if !first_can_be_loop_continue && closure.blocked.binary_search(&ptr).is_ok() {
                return Some(false);
            }
            let bits = closure.by_node.get(&ptr)?;
            let reached = closure
                .global_to_local
                .get(&part_index)
                .is_some_and(|&slot| bits.get(slot));
            if reached {
                Some(true)
            } else if closure.incomplete.contains(&ptr) {
                None
            } else {
                Some(false)
            }
        }
    }
}

pub(crate) fn closure_bits_for(
    graph: &GraphContext,
    local_data: &dyn BaseLocalData,
    closure: &ClosureData,
    from: &GraphPartRef,
    first_can_be_loop_continue: bool,
) -> Option<GraphPartBitSet> {
    match expand_memoized(graph, local_data, closure, from) {
        ExpandMemo::Dead => Some(GraphPartBitSet::new()),
        ExpandMemo::Substituted => None,
        ExpandMemo::Effective(ptr) => {
            if !first_can_be_loop_continue && closure.blocked.binary_search(&ptr).is_ok() {
                return Some(GraphPartBitSet::new());
            }
            if closure.incomplete.contains(&ptr) {
                return None;
            }
            // Expand the region-local set back to
            // global part indices for callers.
            closure.by_node.get(&ptr).map(|bits| {
                let mut expanded = GraphPartBitSet::new();
                for slot in bits.iter_set_bits() {
                    expanded.set(closure.local_to_global[slot]);
                }
                expanded
            })
        }
    }
}
