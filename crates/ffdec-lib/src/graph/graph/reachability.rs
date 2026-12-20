// SPDX-License-Identifier: LGPL-3.0-or-later
//! Reachable/common-part search of `Graph` (split of
//! `Graph.java`): `getReachableParts` both forms,
//! `getNextCommonPart`, `getCommonPart`, `getMostCommonPart`,
//! and the `PartCommon` candidate type.
//!
//! Java `LinkedHashSet<GraphPart>` results are insertion-ordered
//! `Vec<GraphPartRef>` with `(start, end)` membership; Java `==`
//! identity checks on parts are `Rc::ptr_eq`. Java debug-flag
//! `System.err` prints are dropped (flags are constants false).

use std::rc::Rc;

use crate::flash::base_local_data::BaseLocalData;
use crate::graph::graph::Graph;
use crate::graph::graph_part::reachability::leads_to;
use crate::graph::graph_part::{GraphPartRef, contains_part, part_key};
use crate::graph::loop_::LoopRef;
use crate::graph::throw_state::ThrowState;

/// `getCommonPart` memo key: the query's full input
/// (candidate part identities, phase-1 loop key sets,
/// throw-state contents, local-data identity). Branch
/// visits repeat identical queries along different
/// paths; the answer depends only on these inputs.
#[derive(PartialEq, Eq, Hash)]
pub(crate) struct CommonPartKey {
    part_ptrs: Vec<usize>,
    continue_keys: Vec<(i32, i32)>,
    break_keys: Vec<(i32, i32)>,
    throw_fingerprint: Vec<usize>,
    local_data_addr: usize,
}

fn part_ptr(part: &GraphPartRef) -> usize {
    Rc::as_ptr(part).cast::<u8>() as usize
}

/// Content fingerprint of the throw states (ids, kind,
/// and part identities).
fn throw_fingerprint(states: &[ThrowState]) -> Vec<usize> {
    let mut fingerprint = Vec::new();
    for state in states {
        fingerprint.push(state.exception_id.cast_unsigned() as usize);
        fingerprint.push(state.state.cast_unsigned() as usize);
        fingerprint.push(state.target_part.as_ref().map_or(0, |part| part_ptr(part)));
        fingerprint.push(state.start_part.as_ref().map_or(0, |part| part_ptr(part)));
        fingerprint.push(state.throwing_parts.len());
        fingerprint.extend(state.throwing_parts.iter().map(part_ptr));
        fingerprint.push(state.catch_parts.len());
        fingerprint.extend(state.catch_parts.iter().map(part_ptr));
    }
    fingerprint
}

impl CommonPartKey {
    fn new(
        local_data: &dyn BaseLocalData,
        parts: &[GraphPartRef],
        loops: &[LoopRef],
        throw_states: &[ThrowState],
    ) -> Self {
        let mut continue_keys = Vec::new();
        let mut break_keys = Vec::new();
        for loop_ref in loops {
            let borrowed = loop_ref.borrow();
            if borrowed.phase == 1 {
                if let Some(part) = &borrowed.loop_continue {
                    continue_keys.push(part_key(part));
                }
                if let Some(part) = &borrowed.loop_pre_continue {
                    continue_keys.push(part_key(part));
                }
                if let Some(part) = &borrowed.loop_break {
                    break_keys.push(part_key(part));
                }
            }
        }
        continue_keys.sort_unstable();
        continue_keys.dedup();
        break_keys.sort_unstable();
        break_keys.dedup();
        Self {
            part_ptrs: parts.iter().map(part_ptr).collect(),
            continue_keys,
            break_keys,
            throw_fingerprint: throw_fingerprint(throw_states),
            local_data_addr: (local_data as *const dyn BaseLocalData).cast::<u8>() as usize,
        }
    }
}

impl Graph {
    /// Reachable parts from `part` appended to `ret` in visit
    /// order (Java `getReachableParts`).
    pub fn get_reachable_parts(
        &mut self,
        local_data: &dyn BaseLocalData,
        part: &GraphPartRef,
        ret: &mut Vec<GraphPartRef>,
        loops: &[LoopRef],
        throw_states: &[ThrowState],
    ) {
        self.get_reachable_parts_stop(local_data, part, ret, loops, throw_states, &[]);
    }

    /// Common successor of the next parts of `part` (Java
    /// `getNextCommonPart`).
    pub fn get_next_common_part(
        &mut self,
        local_data: &dyn BaseLocalData,
        part: &GraphPartRef,
        loops: &[LoopRef],
        throw_states: &[ThrowState],
    ) -> Option<GraphPartRef> {
        let next_parts = self.get_next_parts(local_data, part);
        self.get_common_part(local_data, Some(part), &next_parts, loops, throw_states)
    }

    /// Common successor of `parts` (Java `getCommonPart`),
    /// memoized per full query key (see
    /// [`CommonPartKey`]).
    pub fn get_common_part(
        &mut self,
        local_data: &dyn BaseLocalData,
        prev: Option<&GraphPartRef>,
        parts: &[GraphPartRef],
        loops: &[LoopRef],
        throw_states: &[ThrowState],
    ) -> Option<GraphPartRef> {
        if parts.is_empty() {
            return None;
        }
        let key = CommonPartKey::new(local_data, parts, loops, throw_states);
        if let Some((_, result)) = self.common_part_cache.get(&key) {
            return result.clone();
        }
        let result = self.get_common_part_compute(local_data, prev, parts, loops, throw_states);
        if self.common_part_cache.len() >= 8192 {
            self.common_part_cache.clear();
        }
        self.common_part_cache
            .insert(key, (parts.to_vec(), result.clone()));
        result
    }

    /// Unmemoized `getCommonPart` search (Java two-phase).
    #[expect(
        clippy::cognitive_complexity,
        reason = "Java getCommonPart two-phase search kept whole"
    )]
    fn get_common_part_compute(
        &mut self,
        local_data: &dyn BaseLocalData,
        _prev: Option<&GraphPartRef>,
        parts: &[GraphPartRef],
        loops: &[LoopRef],
        throw_states: &[ThrowState],
    ) -> Option<GraphPartRef> {
        if parts.is_empty() {
            return None;
        }
        // Java uses the graph code field directly; a missing code
        // (Java: non-null invariant) yields no common part here.
        let code = self.code.clone()?;
        // Java loopContinues/loopBreaks are ArrayLists here,
        // but the reachable sets below are LinkedHashSets;
        // key sets mirror the Java memberships.
        let mut loop_continues: Vec<GraphPartRef> = Vec::new();
        let mut loop_breaks: Vec<GraphPartRef> = Vec::new();
        for loop_ref in loops {
            let borrowed = loop_ref.borrow();
            if borrowed.phase == 1 {
                if let Some(part) = &borrowed.loop_continue {
                    loop_continues.push(part.clone());
                }
                if let Some(part) = &borrowed.loop_pre_continue {
                    loop_continues.push(part.clone());
                }
                if let Some(part) = &borrowed.loop_break {
                    loop_breaks.push(part.clone());
                }
            }
        }
        let loop_continue_keys: std::collections::HashSet<(i32, i32)> =
            loop_continues.iter().map(part_key).collect();
        let loop_break_keys: std::collections::HashSet<(i32, i32)> =
            loop_breaks.iter().map(part_key).collect();

        // Per-source reachable bit sets are fetched once
        // per part (closure/walk) instead of one `leadsTo`
        // (context prepare + cache probe) per pair: the
        // phase-1 cross-product is quadratic in prepares
        // on switch-heavy bodies. Bits are exact for this
        // context, so answers match `leadsTo` bit-for-bit;
        // sources without a fetched set fall back to it.
        let mut bits_cache: std::collections::HashMap<
            usize,
            Option<crate::graph::graph::reachability_cache::PartBitSet>,
            crate::graph::fast_hasher::FastBuildHasher,
        > = crate::graph::fast_hasher::fast_hash_map();
        for p in parts {
            if loop_continue_keys.contains(&part_key(p)) {
                break;
            }
            if loop_break_keys.contains(&part_key(p)) {
                break;
            }
            let p_index = self.get_reachability_part_index(p);
            let mut common = true;
            for q in parts {
                if Rc::ptr_eq(q, p) {
                    continue;
                }
                let q_ptr = Rc::as_ptr(q).cast::<u8>() as usize;
                let entry = bits_cache.entry(q_ptr).or_insert_with(|| {
                    self.closure_reachable_bits(local_data, q, loops, throw_states, false)
                });
                let reachable = entry.as_ref().map(|bits| bits.get(p_index));
                let reachable = reachable.unwrap_or_else(|| {
                    leads_to(
                        local_data,
                        self,
                        code.as_ref(),
                        q,
                        p,
                        loops,
                        throw_states,
                        false,
                    )
                });
                if !reachable {
                    common = false;
                    break;
                }
            }
            if common {
                return Some(p.clone());
            }
        }

        let mut reachable: Vec<Vec<GraphPartRef>> = Vec::new();
        for p in parts {
            let mut r1: Vec<GraphPartRef> = Vec::new();
            self.get_reachable_parts(local_data, p, &mut r1, loops, throw_states);
            if !contains_part(&r1, p) {
                r1.push(p.clone());
            }
            reachable.push(r1);
        }
        let reachable_keys: Vec<std::collections::HashSet<(i32, i32)>> = reachable
            .iter()
            .map(|r| r.iter().map(part_key).collect())
            .collect();
        let first = &reachable[0];
        for p in first.clone() {
            let p_key = part_key(&p);
            let common = reachable_keys.iter().all(|keys| keys.contains(&p_key));
            if common {
                if loop_continue_keys.contains(&p_key) {
                    return None;
                }
                if loop_break_keys.contains(&p_key) {
                    return None;
                }
                return Some(p);
            }
        }
        None
    }
}
