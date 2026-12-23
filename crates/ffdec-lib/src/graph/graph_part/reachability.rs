// SPDX-License-Identifier: LGPL-3.0-or-later
//! Port of `GraphPart.leadsTo` / `hasPathTo` / `getReachableParts`
//! (split of `GraphPart.java`). Java instance methods become free
//! functions over [`GraphPartRef`] (the Rust idiom already used
//! for `sub_parts`), with the `Graph` passed explicitly as in
//! Java.
//!
//! Java `InterruptedException` (cancellable worker) is not
//! modeled in this crate; the interrupt checks are dropped.
//! Java `==` identity checks on parts are `Rc::ptr_eq`; loops'
//! `loopContinue`/`loopPreContinue` identity checks likewise.
//! A null throw target (Java would NPE) contributes nothing.

use std::rc::Rc;

use crate::graph::GraphContext;
use crate::graph::base_local_data::BaseLocalData;
use crate::graph::fast_hasher::FastBuildHasher;
use crate::graph::fast_hasher::fast_hash_map;
use crate::graph::graph_part::GraphPartRef;
use crate::graph::graph_part::part_key;
use crate::graph::graph_part::visited::VisitedGraphParts;
use crate::graph::graph_source::GraphSource;
use crate::graph::graph_target_item::target_base::add_path_steps;
use crate::graph::graph_target_item::target_base::check_print_budget;
use crate::graph::hooks::hooks_dispatch::check_part;
use crate::graph::loop_::LoopRef;
use crate::graph::reachability::closure_plumbing::closure_build_or_extend;
use crate::graph::reachability::closure_plumbing::closure_contains_prepared;
use crate::graph::reachability::closure_plumbing::note_effective_miss;
use crate::graph::reachability::closure_plumbing::prepare_closure_context;
use crate::graph::reachability::reachability_cache::GraphPartBitSet;
use crate::graph::reachability::reachability_plumbing::cache_reachability_prepared;
use crate::graph::reachability::reachability_plumbing::cached_reachability_contains_prepared;
use crate::graph::reachability::reachability_plumbing::get_reachability_part_index;
use crate::graph::reachability::reachability_plumbing::should_cache_reachability_prepared;
use crate::graph::throw_state::ThrowState;

/// Per-walk precomputed context for `hasPathTo` and the
/// transitive closure: phase-1 blocked
/// continue/precontinue identities (sorted, for binary
/// search) and part-key -> throw targets in state order.
/// Semantics/order exactly as the former inline precompute
/// in `hasPathTo`.
pub(crate) struct WalkContext {
    /// Blocked continue/precontinue pointers, sorted.
    pub blocked: Vec<usize>,
    /// Throw targets by throwing-part key.
    pub throw_targets: std::collections::HashMap<(i32, i32), Vec<GraphPartRef>, FastBuildHasher>,
}

/// Builds the [`WalkContext`] for one walk/closure.
#[must_use]
pub(crate) fn walk_context(loops: &[LoopRef], throw_states: &[ThrowState]) -> WalkContext {
    let mut blocked: Vec<usize> = Vec::new();
    for loop_ref in loops {
        let borrowed = loop_ref.borrow();
        if borrowed.phase == 1 {
            for part in [&borrowed.loop_continue, &borrowed.loop_pre_continue]
                .iter()
                .filter_map(|slot| slot.as_ref())
            {
                blocked.push(Rc::as_ptr(part).cast::<u8>() as usize);
            }
        }
    }
    blocked.sort_unstable();
    let mut throw_targets: std::collections::HashMap<
        (i32, i32),
        Vec<GraphPartRef>,
        FastBuildHasher,
    > = fast_hash_map();
    for ts in throw_states {
        if ts.state == 1 {
            continue;
        }
        let Some(target) = &ts.target_part else {
            continue;
        };
        for throwing in &ts.throwing_parts {
            throw_targets
                .entry(part_key(throwing))
                .or_default()
                .push(target.clone());
        }
    }
    WalkContext {
        blocked,
        throw_targets,
    }
}

/// Read-only inputs of [`has_path_to`].
pub struct HasPathToInputs<'a> {
    pub local_data: &'a dyn BaseLocalData,
    pub prev: Option<&'a GraphPartRef>,
    pub from: &'a GraphPartRef,
    pub part: Option<&'a GraphPartRef>,
    pub loops: &'a [LoopRef],
    pub throw_states: &'a [ThrowState],
    pub first_can_be_loop_continue: bool,
}

/// Mutable outputs of [`has_path_to`].
pub struct HasPathToOutputs<'a> {
    pub reachable_parts: Option<&'a mut GraphPartBitSet>,
    pub visited: &'a mut VisitedGraphParts,
}

/// Whether a path exists from `from` to `part` (or reachable-set
/// collection when `part` is `None` and `reachable_parts` is
/// `Some`) — Java `hasPathTo`.
#[must_use]
pub fn has_path_to(
    gr: &mut GraphContext,
    inputs: &HasPathToInputs<'_>,
    outputs: &mut HasPathToOutputs<'_>,
) -> bool {
    let local_data = inputs.local_data;
    let prev = inputs.prev;
    let from = inputs.from;
    let part = inputs.part;
    let loops = inputs.loops;
    let throw_states = inputs.throw_states;
    let first_can_be_loop_continue = inputs.first_can_be_loop_continue;
    let visited = &mut *outputs.visited;
    let mut reachable_parts = outputs.reachable_parts.as_deref_mut();
    let mut todo: Vec<GraphPartRef> = vec![from.clone()];
    let mut first = first_can_be_loop_continue; // Java: "big HACK of how to get always-break working"

    // Java keeps `throwingParts` in a HashSet and scans the
    // (usually short) loop list per node; per-node linear
    // scans of every throw state's part list made the walk
    // quadratic in (nodes x states x throwing). Precompute
    // per-call: continue/precontinue identities (phase-1
    // loops) and part-key -> throw targets in state order.
    // Semantics/order preserved exactly. Blocked
    // identities are a sorted Vec (binary search) and throw
    // targets a fast-hash map (profiling).
    let walk_ctx = walk_context(loops, throw_states);
    let blocked_identities = &walk_ctx.blocked;
    let throw_targets = &walk_ctx.throw_targets;

    'looptodo: while let Some(this_part) = todo.pop() {
        add_path_steps(1);
        // Abort mid-walk once the print budget is spent
        //: one call can otherwise burn far past
        // the budget between `printGraph` loop-top checks.
        check_print_budget();
        let Some(tpart) = check_part(gr, local_data, prev, &this_part) else {
            continue;
        };
        if !Rc::ptr_eq(&tpart, &this_part) {
            todo.push(tpart);
            continue;
        }
        if !first
            && blocked_identities
                .binary_search(&(Rc::as_ptr(&this_part).cast::<u8>() as usize))
                .is_ok()
        {
            continue 'looptodo;
        }
        first = false;
        if visited.contains(&this_part) {
            continue;
        }
        visited.add(&this_part);
        // Index iteration (no successor Vec clone per node).
        let next_len = this_part.borrow().next_parts.len();
        for next_index in 0..next_len {
            let p = this_part.borrow().next_parts[next_index].clone();
            if let Some(bits) = reachable_parts.as_deref_mut() {
                let index = get_reachability_part_index(gr, &p);
                bits.set(index);
            } else if part.is_some_and(|target| Rc::ptr_eq(&p, target)) {
                return true;
            }
            if visited.contains(&p) {
                continue;
            }
            todo.push(p);
        }
        if let Some(targets) = throw_targets.get(&part_key(&this_part)) {
            for p in targets {
                if let Some(bits) = reachable_parts.as_deref_mut() {
                    let index = get_reachability_part_index(gr, p);
                    bits.set(index);
                } else if part.is_some_and(|target| Rc::ptr_eq(p, target)) {
                    return true;
                }
                if visited.contains(p) {
                    continue;
                }
                todo.push(p.clone());
            }
        }
    }
    false
}

/// All parts reachable from `from`, indexed by
/// `Graph::get_reachability_part_index` (Java
/// `GraphPart.getReachableParts`; same semantics as `leads_to`).
pub fn get_reachable_parts(
    local_data: &dyn BaseLocalData,
    gr: &mut GraphContext,
    code: &dyn GraphSource,
    from: &GraphPartRef,
    loops: &[LoopRef],
    throw_states: &[ThrowState],
    first_can_be_loop_continue: bool,
) -> GraphPartBitSet {
    let mut reachable_parts = GraphPartBitSet::new();
    let mut visited = VisitedGraphParts::new(code.size());
    let _ = has_path_to(
        gr,
        &HasPathToInputs {
            local_data,
            prev: None,
            from,
            part: None,
            loops,
            throw_states,
            first_can_be_loop_continue,
        },
        &mut HasPathToOutputs {
            reachable_parts: Some(&mut reachable_parts),
            visited: &mut visited,
        },
    );
    reachable_parts
}

/// Arguments for [`leads_to`].
pub struct LeadsToInputs<'a> {
    pub local_data: &'a dyn BaseLocalData,
    pub gr: &'a mut GraphContext,
    pub code: &'a dyn GraphSource,
    pub from: &'a GraphPartRef,
    pub part: &'a GraphPartRef,
    pub loops: &'a [LoopRef],
    pub throw_states: &'a [ThrowState],
    pub first_can_be_loop_continue: bool,
}

/// Whether `from` leads to `part` (Java `GraphPart.leadsTo`),
/// consulting and populating the graph reachability cache.
#[must_use]
pub fn leads_to(args: LeadsToInputs) -> bool {
    let LeadsToInputs {
        local_data,
        gr,
        code,
        from,
        part,
        loops,
        throw_states,
        first_can_be_loop_continue,
    } = args;
    // The port walk tracks visited parts separately
    // (`VisitedGraphParts`) and never reads
    // `leads_to_mark`; reset best-effort so a loop
    // borrowed by an enclosing print frame (Java
    // holds fields directly) cannot panic here.
    for loop_ref in loops {
        if let Ok(mut borrowed) = loop_ref.try_borrow_mut() {
            borrowed.leads_to_mark = 0;
        }
    }
    let part_index = get_reachability_part_index(gr, part);
    // Prepare the reachability context once for the
    // whole query chain below (closure layers, per-source
    // cache, priming): each helper used to re-run the
    // full context match per question.
    if prepare_closure_context(gr, local_data, loops, throw_states).is_some() {
        // Transitive closure for this context, when built
        //: answers every source in the built region;
        // a miss for an unbuilt source falls through to the
        // per-source cache / walk / closure-extension below.
        if let Some(cached) =
            closure_contains_prepared(gr, local_data, from, first_can_be_loop_continue, part_index)
        {
            return cached;
        }
        if let Some(cached) =
            cached_reachability_contains_prepared(gr, from, first_can_be_loop_continue, part_index)
        {
            return cached;
        }
        // First miss in this effective context: build (or
        // extend) the transitive closure once instead of
        // paying a full walk per source (Java primes
        // per source on its second query,
        // `GraphPart.java:208-211` — the closure primes the
        // whole context at once, so the first miss is the
        // right trigger: first-miss walks in a fresh context
        // are themselves full-region walks).
        if note_effective_miss(gr) >= 1
            && let Some(answer) = closure_build_or_extend(
                gr,
                local_data,
                from,
                loops,
                throw_states,
                first_can_be_loop_continue,
                part_index,
            )
        {
            return answer;
        }
        if should_cache_reachability_prepared(gr, from, first_can_be_loop_continue) {
            let reachable_parts = get_reachable_parts(
                local_data,
                gr,
                code,
                from,
                loops,
                throw_states,
                first_can_be_loop_continue,
            );
            let result = reachable_parts.get(part_index);
            cache_reachability_prepared(gr, from, first_can_be_loop_continue, reachable_parts);
            return result;
        }
    }
    let mut visited = VisitedGraphParts::new(code.size());
    has_path_to(
        gr,
        &HasPathToInputs {
            local_data,
            prev: None,
            from,
            part: Some(part),
            loops,
            throw_states,
            first_can_be_loop_continue,
        },
        &mut HasPathToOutputs {
            reachable_parts: None,
            visited: &mut visited,
        },
    )
}
