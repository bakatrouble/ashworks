// SPDX-License-Identifier: LGPL-3.0-or-later
//! Reachability cache plumbing of `Graph` (split of
//! `Graph.java`): context preparation, cache get/store, part
//! indexing, invalidation.

use std::rc::Rc;

use crate::flash::base_local_data::BaseLocalData;
use crate::graph::graph_part::GraphPartRef;
use crate::graph::loop_::LoopRef;
use crate::graph::reachability::reachability_cache::{
    GraphPartBitSet, ReachabilityCache, ReachabilityContext, ReachabilitySourceKey, identity_addr,
};
use crate::graph::throw_state::ThrowState;
use crate::graph::{
    GraphContext, MAX_REACHABILITY_CACHE_ROWS, MAX_REACHABILITY_CACHE_WORDS,
    MAX_REACHABILITY_CONTEXTS,
};

pub(crate) fn prepare_reachability_cache(
    graph: &mut GraphContext,
    local_data_addr: usize,
    loops: &[LoopRef],
    throw_states: &[ThrowState],
) {
    // Java only snapshots a context on mismatch
    // (Graph.java prepareReachabilityCache); building the
    // fresh snapshot per call cloned every loop/throw list
    // per leadsTo.
    if graph
        .reach
        .reachability_context
        .as_ref()
        .is_some_and(|current| current.matches(local_data_addr, loops, throw_states))
    {
        return;
    }
    let fresh = ReachabilityContext::new(local_data_addr, loops, throw_states);
    graph.reach.reachability_cache_index = graph
        .reach
        .reachability_caches
        .iter()
        .position(|(known, _)| known.context_equals(&fresh));
    graph.reach.reachability_context = Some(fresh);
    if graph.reach.reachability_cache_index.is_none()
        && graph.reach.reachability_cache_words < MAX_REACHABILITY_CACHE_WORDS
        && graph.reach.reachability_caches.len() < MAX_REACHABILITY_CONTEXTS
    {
        graph.reach.reachability_caches.push((
            ReachabilityContext::new(local_data_addr, loops, throw_states),
            ReachabilityCache::default(),
        ));
        graph.reach.slot_effective.push(None);
        graph.reach.reachability_cache_index = Some(graph.reach.reachability_caches.len() - 1);
    }
}

fn current_cache_mut(graph: &mut GraphContext) -> Option<&mut ReachabilityCache> {
    let index = graph.reach.reachability_cache_index?;
    graph
        .reach
        .reachability_caches
        .get_mut(index)
        .map(|(_, cache)| cache)
}

pub fn get_cached_reachability(
    graph: &mut GraphContext,
    local_data: &dyn BaseLocalData,
    from: &GraphPartRef,
    loops: &[LoopRef],
    throw_states: &[ThrowState],
    first_can_be_loop_continue: bool,
) -> Option<GraphPartBitSet> {
    prepare_reachability_cache(graph, identity_addr(local_data), loops, throw_states);
    let key = ReachabilitySourceKey::new(from.clone(), first_can_be_loop_continue);
    current_cache_mut(graph).and_then(|cache| cache.get(&key).cloned())
}

pub fn cached_reachability_contains(
    graph: &mut GraphContext,
    local_data: &dyn BaseLocalData,
    from: &GraphPartRef,
    loops: &[LoopRef],
    throw_states: &[ThrowState],
    first_can_be_loop_continue: bool,
    part_index: usize,
) -> Option<bool> {
    prepare_reachability_cache(graph, identity_addr(local_data), loops, throw_states);
    cached_reachability_contains_prepared(graph, from, first_can_be_loop_continue, part_index)
}

pub(crate) fn cached_reachability_contains_prepared(
    graph: &mut GraphContext,
    from: &GraphPartRef,
    first_can_be_loop_continue: bool,
    part_index: usize,
) -> Option<bool> {
    let key = ReachabilitySourceKey::new(from.clone(), first_can_be_loop_continue);
    current_cache_mut(graph)
        .and_then(|cache| cache.get(&key))
        .map(|bits| bits.get(part_index))
}

pub fn should_cache_reachability(
    graph: &mut GraphContext,
    local_data: &dyn BaseLocalData,
    from: &GraphPartRef,
    loops: &[LoopRef],
    throw_states: &[ThrowState],
    first_can_be_loop_continue: bool,
) -> bool {
    prepare_reachability_cache(graph, identity_addr(local_data), loops, throw_states);
    should_cache_reachability_prepared(graph, from, first_can_be_loop_continue)
}

pub(crate) fn should_cache_reachability_prepared(
    graph: &mut GraphContext,
    from: &GraphPartRef,
    first_can_be_loop_continue: bool,
) -> bool {
    if graph.reach.reachability_cache_words >= MAX_REACHABILITY_CACHE_WORDS {
        return false;
    }
    let key = ReachabilitySourceKey::new(from.clone(), first_can_be_loop_continue);
    match current_cache_mut(graph) {
        // Per-context row cap: budgets checked
        // before marking, as Java's full check was.
        Some(cache) if cache.row_count() < MAX_REACHABILITY_CACHE_ROWS => !cache.mark_queried(&key),
        _ => false,
    }
}

pub fn cache_reachability(
    graph: &mut GraphContext,
    local_data: &dyn BaseLocalData,
    from: &GraphPartRef,
    loops: &[LoopRef],
    throw_states: &[ThrowState],
    first_can_be_loop_continue: bool,
    reachable_parts: GraphPartBitSet,
) {
    prepare_reachability_cache(graph, identity_addr(local_data), loops, throw_states);
    cache_reachability_prepared(graph, from, first_can_be_loop_continue, reachable_parts);
}

pub(crate) fn cache_reachability_prepared(
    graph: &mut GraphContext,
    from: &GraphPartRef,
    first_can_be_loop_continue: bool,
    reachable_parts: GraphPartBitSet,
) {
    let key = ReachabilitySourceKey::new(from.clone(), first_can_be_loop_continue);
    let new_words = reachable_parts.word_count();
    let total_words = graph.reach.reachability_cache_words;
    let old_words = match current_cache_mut(graph) {
        Some(cache) => {
            if cache.words_of(&key).is_none()
                && (cache.row_count() >= MAX_REACHABILITY_CACHE_ROWS
                    || total_words + new_words > MAX_REACHABILITY_CACHE_WORDS)
            {
                return;
            }
            cache.words_of(&key)
        }
        None => return,
    };
    let is_new = match current_cache_mut(graph) {
        Some(cache) => cache.insert(&key, reachable_parts),
        None => return,
    };
    if is_new {
        graph.reach.reachability_cache_words += new_words;
    } else {
        graph.reach.reachability_cache_words =
            graph.reach.reachability_cache_words + new_words - old_words.unwrap_or(0);
    }
}

pub fn get_reachability_part_index(graph: &mut GraphContext, part: &GraphPartRef) -> usize {
    // Java identity map lookup (was a linear
    // ptr_eq scan over every indexed part).
    let addr = Rc::as_ptr(part).cast::<u8>() as usize;
    if let Some(index) = graph
        .reach
        .reachability_part_index_by_ptr
        .get(&addr)
        .copied()
    {
        return index;
    }
    let index = graph.reach.reachability_part_indices.len();
    graph
        .reach
        .reachability_part_index_by_ptr
        .insert(addr, index);
    graph.reach.reachability_part_indices.push(part.clone());
    index
}

pub fn invalidate_reachability_cache(graph: &mut GraphContext) {
    graph.reach.reachability_context = None;
    graph.reach.reachability_cache_index = None;
    graph.reach.reachability_caches.clear();
    graph.reach.reachability_part_indices.clear();
    graph.reach.reachability_part_index_by_ptr.clear();
    graph.reach.reachability_cache_words = 0;
    graph.reach.closure_words = 0;
    graph.reach.effective_contexts.clear();
    graph.reach.effective_by_hash.clear();
    graph.reach.slot_effective.clear();
    graph.reach.effective_misses.clear();
    graph.reach.closures.clear();
    graph.reach.closure_tried.clear();
    graph.reach.closure_eff_current = None;
    graph.reach.graphreach_memo.clear();
    graph.reach.graphreach_memo_refs = 0;
}
