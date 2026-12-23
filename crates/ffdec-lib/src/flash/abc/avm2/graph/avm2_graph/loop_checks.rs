// SPDX-License-Identifier: LGPL-3.0-or-later
//! Loop/visited hook split of `AVM2Graph`:
//! `canHandleVisited`, `isPartReturnOnly`,
//! `canUsePrecontinue`, `canHandleLoop`.

use crate::flash::abc::avm2::instructions::avm2_instructions;
use crate::flash::abc::avm2::instructions::ins_behavior::behavior_for;
use crate::flash::abc::avm2_local_data::Avm2LocalData;
use crate::flash::base_local_data::BaseLocalData;
use crate::graph::graph::GraphContext;
use crate::graph::graph_part::{GraphPartRef, part_eq, part_key};
use crate::graph::loop_::LoopRef;
use crate::graph::throw_state::ThrowState;

use super::Avm2Graph;
use crate::graph::fast_hasher::FastBuildHasher;
use crate::graph::fast_hasher::FastHashMap;
use crate::graph::fast_hasher::fast_hash_map;
use crate::graph::fast_hasher::fast_hash_set;

impl Avm2Graph {
    /// Java `isPartReturnOnly`.
    pub(super) fn is_part_return_only_avm2(&self, part: &GraphPartRef) -> bool {
        let mut current = part.clone();
        // Visited by part key (Java `part_eq` membership):
        // a linear Vec scan is quadratic on long chains.
        let mut visited: std::collections::HashSet<(i32, i32), FastBuildHasher> = fast_hash_set();
        while visited.insert(part_key(&current)) {
            let (start, end, next_parts) = {
                let borrowed = current.borrow();
                (borrowed.start, borrowed.end, borrowed.next_parts.clone())
            };
            let code = self.code.borrow();
            let code_len = i32::try_from(code.code.len()).unwrap_or(i32::MAX);
            if start < 0 || end < start || end >= code_len {
                return false;
            }
            for ip in start..=end {
                let opcode = code
                    .code
                    .get(usize::try_from(ip).unwrap_or(0))
                    .map(|ins| ins.definition.code);
                if opcode == Some(avm2_instructions::ReturnVoid) {
                    return ip == end;
                }
                let ignorable = opcode == Some(avm2_instructions::Label)
                    || opcode == Some(avm2_instructions::DebugLine)
                    || opcode == Some(avm2_instructions::Nop)
                    || (opcode == Some(avm2_instructions::Jump) && ip == end);
                if !ignorable {
                    return false;
                }
            }
            if next_parts.len() != 1 {
                return false;
            }
            current = next_parts[0].clone();
        }
        false
    }

    /// Java `canHandleVisited`.
    pub(super) fn can_handle_visited_avm2(
        &self,
        graph: &GraphContext,
        local_data: &dyn BaseLocalData,
        part: &GraphPartRef,
    ) -> bool {
        if self.is_part_return_only_avm2(part) {
            // Several switch cases may return at the same
            // instruction. Emit return in each path instead
            // of a goto to that return.
            return false;
        }
        let _ = graph;
        let Some(avm2_data) = local_data.as_any().downcast_ref::<Avm2LocalData>() else {
            return true;
        };
        let Some(body) = &self.body else {
            return true;
        };
        for exception in &body.exceptions {
            if avm2_data.parsed_exceptions.contains(exception) {
                continue;
            }
            let fix_start = {
                let code = self.code.borrow();
                code.adr2pos_nearest(i64::from(exception.from_offset), true)
                    .unwrap_or(-1)
            };
            if part.borrow().start == fix_start {
                return false;
            }
        }
        true
    }

    /// Java `canUsePrecontinue`.
    pub(super) fn can_use_precontinue_avm2(
        &self,
        _local_data: &dyn BaseLocalData,
        loop_: &LoopRef,
    ) -> bool {
        let borrowed = loop_.borrow();
        let Some(loop_continue) = borrowed.loop_continue.clone() else {
            return true;
        };
        let loop_break = borrowed.loop_break.clone();
        let loop_pre_continue = borrowed.loop_pre_continue.clone();
        drop(borrowed);
        let code = self.code.borrow();
        let code_len = i32::try_from(code.code.len()).unwrap_or(i32::MAX);
        for ip in loop_continue.borrow().start..=loop_continue.borrow().end {
            if ip >= code_len {
                break;
            }
            let is_has_next2 = code
                .code
                .get(usize::try_from(ip).unwrap_or(0))
                .is_some_and(|ins| ins.definition.code == avm2_instructions::HasNext2);
            if is_has_next2 {
                // for-in/for-each have no increment clause. Keep
                // a shared tail inside the body, so it also
                // follows the switch's branches.
                return false;
            }
        }
        let Some(pre_continue) = loop_pre_continue else {
            return true;
        };
        // Depths by part key (Java `HashMap<GraphPart,
        // Integer>` with start/end equality): a linear
        // Vec scan is quadratic over the walked region.
        let mut scope_depths: FastHashMap<(i32, i32), i32> = fast_hash_map();
        scope_depths.insert(part_key(&pre_continue), 0);
        let mut pending: Vec<GraphPartRef> = vec![pre_continue];
        while let Some(part) = pending.pop() {
            let Some(scope_depth) = scope_depths.get(&part_key(&part)).copied() else {
                continue;
            };
            if part_eq(&part, &loop_continue)
                || loop_break
                    .as_ref()
                    .is_some_and(|part_ref| part_eq(&part, part_ref))
            {
                if scope_depth != 0 {
                    return false;
                }
                continue;
            }
            let mut depth = scope_depth;
            let (start, end) = {
                let borrowed = part.borrow();
                (borrowed.start, borrowed.end)
            };
            for ip in start..=end {
                if ip >= code_len {
                    break;
                }
                let delta = match code.code.get(usize::try_from(ip).unwrap_or(0)) {
                    Some(ins) => match behavior_for(ins.definition.code) {
                        Some(behavior) => behavior.scope_stack_delta(ins, Some(&self.abc)),
                        None => 0,
                    },
                    None => 0,
                };
                depth += delta;
                if depth < 0 {
                    // This tail leaves a scope opened in the
                    // body and cannot be translated early as
                    // a for increment. Balanced scopes inside
                    // an increment (such as XML filters) are
                    // allowed.
                    return false;
                }
            }
            for next in part.borrow().next_parts.clone() {
                if let Some(old_depth) = scope_depths.get(&part_key(&next)) {
                    if *old_depth != depth {
                        return false;
                    }
                } else {
                    scope_depths.insert(part_key(&next), depth);
                    pending.push(next);
                }
            }
        }
        true
    }

    /// Java `canHandleLoop`.
    pub(super) fn can_handle_loop_avm2(
        &self,
        local_data: &dyn BaseLocalData,
        part: &GraphPartRef,
        loops: &[LoopRef],
    ) -> bool {
        let to_be_loop = loops.iter().find(|el| {
            let borrowed = el.borrow();
            borrowed.phase == 0
                && borrowed
                    .loop_continue
                    .as_ref()
                    .is_some_and(|cont| part_eq(cont, part))
        });
        let Some(to_be_loop) = to_be_loop else {
            return true;
        };
        let Some(avm2_data) = local_data.as_any().downcast_ref::<Avm2LocalData>() else {
            return true;
        };
        let Some(body) = &self.body else {
            return true;
        };
        let mut in_try = false;
        for exception in &body.exceptions {
            if avm2_data.parsed_exceptions.contains(exception) {
                continue;
            }
            let (fix_start, fix_end) = {
                let code = self.code.borrow();
                (
                    code.adr2pos_nearest(i64::from(exception.from_offset), true)
                        .unwrap_or(-1),
                    code.adr2pos_nearest(i64::from(exception.to_offset), true)
                        .unwrap_or(-1),
                )
            };
            if part.borrow().start == fix_start {
                in_try = true;
                for back_edge in to_be_loop.borrow().back_edges.clone() {
                    let back_start = back_edge.borrow().start;
                    if back_start < fix_start || back_start >= fix_end {
                        // exists a backedge that is outside of try..catch
                        return true;
                    }
                }
            }
        }
        if in_try {
            // it is in try and there's no backedge that's
            // outside try
            return false;
        }
        true
    }
}

impl Avm2Graph {
    /// Java `canBeBreakCandidate` body: parts targeted
    /// by a throw state cannot be break candidates.
    pub(super) fn can_be_break_candidate_avm2(
        &self,
        part: &GraphPartRef,
        throw_states: &[ThrowState],
    ) -> bool {
        let _ = self;
        for throw_state in throw_states {
            if let Some(target) = &throw_state.target_part
                && part_eq(target, part)
            {
                return false;
            }
        }
        true
    }
}
