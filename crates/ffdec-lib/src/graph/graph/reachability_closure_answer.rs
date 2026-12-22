// SPDX-License-Identifier: LGPL-3.0-or-later
//! Closure query answers of `Graph` (split of
//! `reachability_closure.rs`): memoized `checkPart`
//! expansion and bit answers over built layers.

use crate::flash::base_local_data::BaseLocalData;
use crate::graph::graph::GraphContext;
use crate::graph::graph::reachability_cache::{ClosureData, ExpandMemo, PartBitSet};
use crate::graph::graph::reachability_closure::Expand;
use crate::graph::graph::reachability_closure_dp::part_ptr;
use crate::graph::graph_part::GraphPartRef;

impl GraphContext {
    /// `expand_part` memoized per closure layer (the
    /// layer's effective context fixes the finally-throw
    /// set `checkPart` reads): repeated queries for the
    /// same source skip the `checkPart` walk.
    fn expand_memoized(
        &self,
        local_data: &dyn BaseLocalData,
        closure: &ClosureData,
        part: &GraphPartRef,
    ) -> ExpandMemo {
        let raw_ptr = part_ptr(part);
        if let Some(memo) = closure.expand_memo.borrow().get(&raw_ptr) {
            return *memo;
        }
        let memo = match self.expand_part(local_data, part) {
            Expand::Dead => ExpandMemo::Dead,
            Expand::Effective(effective) => ExpandMemo::Effective(part_ptr(&effective)),
            Expand::Substituted => ExpandMemo::Substituted,
        };
        closure.expand_memo.borrow_mut().insert(raw_ptr, memo);
        memo
    }

    /// Answers a `leadsTo` query from a built closure:
    /// dead entry -> false; blocked entry (unless
    /// `first_can_be_loop_continue`) -> false; otherwise
    /// the entry node's reachable bit (`None` when the
    /// entry is outside the built region, substituted, or
    /// incomplete with the bit clear — a set bit is exact
    /// even for incomplete entries).
    pub(crate) fn closure_answer(
        &self,
        local_data: &dyn BaseLocalData,
        closure: &ClosureData,
        from: &GraphPartRef,
        first_can_be_loop_continue: bool,
        part_index: usize,
    ) -> Option<bool> {
        match self.expand_memoized(local_data, closure, from) {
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

    /// Reachable bit set for `from` from a built closure
    /// (dead/blocked entry -> empty set; `None` when the
    /// entry is outside the built region, substituted, or
    /// incomplete — a partial set cannot answer.
    pub(crate) fn closure_bits_for(
        &self,
        local_data: &dyn BaseLocalData,
        closure: &ClosureData,
        from: &GraphPartRef,
        first_can_be_loop_continue: bool,
    ) -> Option<PartBitSet> {
        match self.expand_memoized(local_data, closure, from) {
            ExpandMemo::Dead => Some(PartBitSet::new()),
            ExpandMemo::Substituted => None,
            ExpandMemo::Effective(ptr) => {
                if !first_can_be_loop_continue && closure.blocked.binary_search(&ptr).is_ok() {
                    return Some(PartBitSet::new());
                }
                if closure.incomplete.contains(&ptr) {
                    return None;
                }
                // Expand the region-local set back to
                // global part indices for callers.
                closure.by_node.get(&ptr).map(|bits| {
                    let mut expanded = PartBitSet::new();
                    for slot in bits.iter_set_bits() {
                        expanded.set(closure.local_to_global[slot]);
                    }
                    expanded
                })
            }
        }
    }
}
