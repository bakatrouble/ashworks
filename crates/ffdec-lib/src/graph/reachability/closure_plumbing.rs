// SPDX-License-Identifier: LGPL-3.0-or-later
//! Closure cache plumbing of `Graph` (split of
//! `reachability_plumbing.rs`): effective
//! context resolution, closure query/build/store with
//! LRU eviction over the total word cap.
//!
//! Storage is layered per effective context: each build
//! (seeded at a query source) appends one layer whose
//! sets are exact over its cone in its own region-local
//! slot space; queries try layers until one answers
//! exactly (set bit, or clear bit on a complete entry).

use crate::graph::GraphContext;
use crate::graph::base_local_data::BaseLocalData;
use crate::graph::graph_part::GraphPartRef;
use crate::graph::loop_::LoopRef;
use crate::graph::reachability::reachability_cache::ClosureData;
use crate::graph::reachability::reachability_cache::{
    GraphPartBitSet, MAX_CLOSURE_WORDS_PER_CONTEXT, MAX_CLOSURE_WORDS_TOTAL, identity_addr,
};
use crate::graph::reachability::reachability_closure::BuildClosureRegionInputs;
use crate::graph::reachability::reachability_closure::build_closure_region;
use crate::graph::reachability::reachability_closure_answer::closure_answer;
use crate::graph::reachability::reachability_closure_answer::closure_bits_for;
use crate::graph::reachability::reachability_plumbing::prepare_reachability_cache;
use crate::graph::structure::effective_context::EffectiveContext;
use crate::graph::throw_state::ThrowState;

pub fn closure_contains(
    graph: &mut GraphContext,
    local_data: &dyn BaseLocalData,
    from: &GraphPartRef,
    loops: &[LoopRef],
    throw_states: &[ThrowState],
    first_can_be_loop_continue: bool,
    part_index: usize,
) -> Option<bool> {
    prepare_closure_context(graph, local_data, loops, throw_states)?;
    closure_contains_prepared(
        graph,
        local_data,
        from,
        first_can_be_loop_continue,
        part_index,
    )
}

pub(crate) fn prepare_closure_context(
    graph: &mut GraphContext,
    local_data: &dyn BaseLocalData,
    loops: &[LoopRef],
    throw_states: &[ThrowState],
) -> Option<usize> {
    graph.reach.closure_eff_current = None;
    prepare_reachability_cache(graph, identity_addr(local_data), loops, throw_states);
    let slot = graph.reach.reachability_cache_index?;
    let effective = effective_id_for_slot(graph, slot, local_data, loops, throw_states);
    graph.reach.closure_eff_current = Some(effective);
    Some(slot)
}

pub(crate) fn closure_contains_prepared(
    graph: &mut GraphContext,
    local_data: &dyn BaseLocalData,
    from: &GraphPartRef,
    first_can_be_loop_continue: bool,
    part_index: usize,
) -> Option<bool> {
    let effective = graph.reach.closure_eff_current?;
    let layers = graph.reach.closures.get(&effective)?;
    let mut answer: Option<bool> = None;
    for layer in layers {
        match closure_answer(
            graph,
            local_data,
            layer,
            from,
            first_can_be_loop_continue,
            part_index,
        ) {
            // A set bit is exact in every layer; a
            // clear bit is exact only on complete
            // entries (closure_answer already yields
            // None for incomplete clears).
            Some(true) => {
                answer = Some(true);
                break;
            }
            Some(false) => {
                answer = Some(false);
            }
            None => {}
        }
    }
    if answer.is_some() {
        graph.reach.closure_tick += 1;
        let tick = graph.reach.closure_tick;
        if let Some(layers) = graph.reach.closures.get_mut(&effective) {
            for layer in layers.iter_mut() {
                layer.last_used = tick;
            }
        }
        return answer;
    }
    None
}

fn effective_id_for_slot(
    graph: &mut GraphContext,
    slot: usize,
    local_data: &dyn BaseLocalData,
    loops: &[LoopRef],
    throw_states: &[ThrowState],
) -> usize {
    if let Some(Some(id)) = graph.reach.slot_effective.get(slot) {
        return *id;
    }
    let snapshot = EffectiveContext::new(local_data, loops, throw_states);
    let hash = snapshot.hash_key();
    let found = graph.reach.effective_by_hash.get(&hash).and_then(|bucket| {
        bucket
            .iter()
            .copied()
            .find(|&candidate| graph.reach.effective_contexts[candidate] == snapshot)
    });
    let id = if let Some(position) = found {
        position
    } else {
        let id = graph.reach.effective_contexts.len();
        graph.reach.effective_contexts.push(snapshot);
        graph.reach.effective_misses.push(0);
        graph
            .reach
            .effective_by_hash
            .entry(hash)
            .or_default()
            .push(id);
        id
    };
    if graph.reach.slot_effective.len() <= slot {
        graph.reach.slot_effective.resize(slot + 1, None);
    }
    graph.reach.slot_effective[slot] = Some(id);
    id
}

pub fn note_effective_miss(graph: &mut GraphContext) -> u32 {
    match graph.reach.closure_eff_current {
        Some(effective) => {
            graph.reach.effective_misses[effective] += 1;
            graph.reach.effective_misses[effective]
        }
        None => 0,
    }
}

pub fn closure_build_or_extend(
    graph: &mut GraphContext,
    local_data: &dyn BaseLocalData,
    from: &GraphPartRef,
    loops: &[LoopRef],
    throw_states: &[ThrowState],
    first_can_be_loop_continue: bool,
    part_index: usize,
) -> Option<bool> {
    let built = build_closure_for_current(
        graph,
        local_data,
        from,
        loops,
        throw_states,
        first_can_be_loop_continue,
    )?;
    closure_answer(
        graph,
        local_data,
        &built,
        from,
        first_can_be_loop_continue,
        part_index,
    )
}

pub fn closure_reachable_bits(
    graph: &mut GraphContext,
    local_data: &dyn BaseLocalData,
    from: &GraphPartRef,
    loops: &[LoopRef],
    throw_states: &[ThrowState],
    first_can_be_loop_continue: bool,
) -> Option<GraphPartBitSet> {
    graph.reach.closure_eff_current = None;
    prepare_reachability_cache(graph, identity_addr(local_data), loops, throw_states);
    let slot = graph.reach.reachability_cache_index?;
    let effective = effective_id_for_slot(graph, slot, local_data, loops, throw_states);
    graph.reach.closure_eff_current = Some(effective);
    if let Some(layers) = graph.reach.closures.get(&effective) {
        for layer in layers {
            if let Some(bits) =
                closure_bits_for(graph, local_data, layer, from, first_can_be_loop_continue)
            {
                return Some(bits);
            }
        }
    }
    let built = build_closure_for_current(
        graph,
        local_data,
        from,
        loops,
        throw_states,
        first_can_be_loop_continue,
    )?;
    closure_bits_for(graph, local_data, &built, from, first_can_be_loop_continue)
}

fn build_closure_for_current(
    graph: &mut GraphContext,
    local_data: &dyn BaseLocalData,
    seed: &GraphPartRef,
    loops: &[LoopRef],
    throw_states: &[ThrowState],
    first_can_be_loop_continue: bool,
) -> Option<ClosureData> {
    let effective = graph.reach.closure_eff_current?;
    build_closure_for_current_as(BuildClosureForCurrentAsInputs {
        graph,
        effective,
        local_data,
        seed,
        loops,
        throw_states,
        first_can_be_loop_continue,
        blocked_override: None,
    })
}

/// Arguments for [`build_closure_for_current_as`].
struct BuildClosureForCurrentAsInputs<'a> {
    pub graph: &'a mut GraphContext,
    pub effective: usize,
    pub local_data: &'a dyn BaseLocalData,
    pub seed: &'a GraphPartRef,
    pub loops: &'a [LoopRef],
    pub throw_states: &'a [ThrowState],
    pub first_can_be_loop_continue: bool,
    pub blocked_override: Option<&'a [usize]>,
}

fn build_closure_for_current_as(args: BuildClosureForCurrentAsInputs) -> Option<ClosureData> {
    let BuildClosureForCurrentAsInputs {
        graph,
        effective,
        local_data,
        seed,
        loops,
        throw_states,
        first_can_be_loop_continue,
        blocked_override,
    } = args;
    if graph.reach.closure_tried.contains(&effective) {
        return None;
    }
    // Take the stored layers out while building (the
    // build borrows `&mut self` for part indexing);
    // they act as extension terminals and are put
    // back with the new layer appended on every path.
    let mut layers = graph.reach.closures.remove(&effective).unwrap_or_default();
    let existing_words: usize = layers.iter().map(|layer| layer.words).sum();
    let built = build_closure_region(BuildClosureRegionInputs {
        graph,
        local_data,
        seed,
        loops,
        throw_states,
        first_can_be_loop_continue,
        existing: &layers,
        blocked_override,
    });
    let Some(mut built) = built else {
        graph.reach.closures.insert(effective, layers);
        graph.reach.closure_tried.insert(effective);
        return None;
    };
    // Store as a new layer unless the context would
    // exceed the per-context cap; the built region
    // still answers the triggering query.
    if existing_words + built.words > MAX_CLOSURE_WORDS_PER_CONTEXT {
        graph.reach.closures.insert(effective, layers);
        graph.reach.closure_tried.insert(effective);
        return Some(built);
    }
    let built_words = built.words;
    graph.reach.closure_tick += 1;
    built.last_used = graph.reach.closure_tick;
    evict_closures_for(graph, built_words, effective);
    graph.reach.closure_words += built_words;
    layers.push(built.clone());
    graph.reach.closures.insert(effective, layers);
    Some(built)
}

fn evict_closures_for(graph: &mut GraphContext, need: usize, keep_effective: usize) {
    while graph.reach.closure_words + need > MAX_CLOSURE_WORDS_TOTAL {
        let mut victim: Option<(u64, usize, usize)> = None;
        for (&effective, layers) in &graph.reach.closures {
            if effective == keep_effective {
                continue;
            }
            let used = layers
                .iter()
                .map(|layer| layer.last_used)
                .min()
                .unwrap_or(0);
            let words: usize = layers.iter().map(|layer| layer.words).sum();
            if victim.is_none_or(|(used_best, _, _)| used < used_best) {
                victim = Some((used, effective, words));
            }
        }
        let Some((_, effective, words)) = victim else {
            break;
        };
        graph.reach.closures.remove(&effective);
        graph.reach.closure_words -= words;
    }
}
