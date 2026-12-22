// SPDX-License-Identifier: LGPL-3.0-or-later
//! Reachability cache plumbing of `Graph` (split of
//! `Graph.java`): context preparation, cache get/store, part
//! indexing, invalidation.

use std::rc::Rc;

use crate::flash::base_local_data::BaseLocalData;
use crate::graph::graph::reachability_cache::{
    PartBitSet, ReachabilityCache, ReachabilityContext, ReachabilitySourceKey, identity_addr,
};
use crate::graph::graph::{
    GraphContext, MAX_REACHABILITY_CACHE_ROWS, MAX_REACHABILITY_CACHE_WORDS,
    MAX_REACHABILITY_CONTEXTS,
};
use crate::graph::graph_part::GraphPartRef;
use crate::graph::loop_::LoopRef;
use crate::graph::throw_state::ThrowState;

impl GraphContext {
    // ---- reachability cache plumbing (Java methods) ----

    pub(crate) fn prepare_reachability_cache(
        &mut self,
        local_data_addr: usize,
        loops: &[LoopRef],
        throw_states: &[ThrowState],
    ) {
        // Java only snapshots a context on mismatch
        // (Graph.java prepareReachabilityCache); building the
        // fresh snapshot per call cloned every loop/throw list
        // per leadsTo.
        if self
            .reachability_context
            .as_ref()
            .is_some_and(|current| current.matches(local_data_addr, loops, throw_states))
        {
            return;
        }
        let fresh = ReachabilityContext::new(local_data_addr, loops, throw_states);
        self.reachability_cache_index = self
            .reachability_caches
            .iter()
            .position(|(known, _)| known.context_equals(&fresh));
        self.reachability_context = Some(fresh);
        if self.reachability_cache_index.is_none()
            && self.reachability_cache_words < MAX_REACHABILITY_CACHE_WORDS
            && self.reachability_caches.len() < MAX_REACHABILITY_CONTEXTS
        {
            self.reachability_caches.push((
                ReachabilityContext::new(local_data_addr, loops, throw_states),
                ReachabilityCache::default(),
            ));
            self.slot_effective.push(None);
            self.reachability_cache_index = Some(self.reachability_caches.len() - 1);
        }
    }

    fn current_cache_mut(&mut self) -> Option<&mut ReachabilityCache> {
        let index = self.reachability_cache_index?;
        self.reachability_caches
            .get_mut(index)
            .map(|(_, cache)| cache)
    }

    /// Cached reachable set from `from`, if computed (Java
    /// `getCachedReachability`).
    pub fn get_cached_reachability(
        &mut self,
        local_data: &dyn BaseLocalData,
        from: &GraphPartRef,
        loops: &[LoopRef],
        throw_states: &[ThrowState],
        first_can_be_loop_continue: bool,
    ) -> Option<PartBitSet> {
        self.prepare_reachability_cache(identity_addr(local_data), loops, throw_states);
        let key = ReachabilitySourceKey::new(from.clone(), first_can_be_loop_continue);
        self.current_cache_mut()
            .and_then(|cache| cache.get(&key).cloned())
    }

    /// Cached reachability bit for `part_index`, if computed
    /// (Java `getCachedReachability(...).get(index)` without
    /// cloning the whole bit set).
    pub fn cached_reachability_contains(
        &mut self,
        local_data: &dyn BaseLocalData,
        from: &GraphPartRef,
        loops: &[LoopRef],
        throw_states: &[ThrowState],
        first_can_be_loop_continue: bool,
        part_index: usize,
    ) -> Option<bool> {
        self.prepare_reachability_cache(identity_addr(local_data), loops, throw_states);
        self.cached_reachability_contains_prepared(from, first_can_be_loop_continue, part_index)
    }

    /// `cached_reachability_contains` after the cache
    /// context was prepared for this query chain.
    pub(crate) fn cached_reachability_contains_prepared(
        &mut self,
        from: &GraphPartRef,
        first_can_be_loop_continue: bool,
        part_index: usize,
    ) -> Option<bool> {
        let key = ReachabilitySourceKey::new(from.clone(), first_can_be_loop_continue);
        self.current_cache_mut()
            .and_then(|cache| cache.get(&key))
            .map(|bits| bits.get(part_index))
    }

    /// Whether reachability from `from` should be computed and
    /// cached (Java `shouldCacheReachability`; first query for a
    /// source computes uncached, repeats use the cache).
    pub fn should_cache_reachability(
        &mut self,
        local_data: &dyn BaseLocalData,
        from: &GraphPartRef,
        loops: &[LoopRef],
        throw_states: &[ThrowState],
        first_can_be_loop_continue: bool,
    ) -> bool {
        self.prepare_reachability_cache(identity_addr(local_data), loops, throw_states);
        self.should_cache_reachability_prepared(from, first_can_be_loop_continue)
    }

    /// `should_cache_reachability` after preparation.
    pub(crate) fn should_cache_reachability_prepared(
        &mut self,
        from: &GraphPartRef,
        first_can_be_loop_continue: bool,
    ) -> bool {
        if self.reachability_cache_words >= MAX_REACHABILITY_CACHE_WORDS {
            return false;
        }
        let key = ReachabilitySourceKey::new(from.clone(), first_can_be_loop_continue);
        match self.current_cache_mut() {
            // Per-context row cap: budgets checked
            // before marking, as Java's full check was.
            Some(cache) if cache.row_count() < MAX_REACHABILITY_CACHE_ROWS => {
                !cache.mark_queried(&key)
            }
            _ => false,
        }
    }

    /// Caches a reachable set (Java `cacheReachability`).
    pub fn cache_reachability(
        &mut self,
        local_data: &dyn BaseLocalData,
        from: &GraphPartRef,
        loops: &[LoopRef],
        throw_states: &[ThrowState],
        first_can_be_loop_continue: bool,
        reachable_parts: PartBitSet,
    ) {
        self.prepare_reachability_cache(identity_addr(local_data), loops, throw_states);
        self.cache_reachability_prepared(from, first_can_be_loop_continue, reachable_parts);
    }

    /// `cache_reachability` after preparation.
    pub(crate) fn cache_reachability_prepared(
        &mut self,
        from: &GraphPartRef,
        first_can_be_loop_continue: bool,
        reachable_parts: PartBitSet,
    ) {
        let key = ReachabilitySourceKey::new(from.clone(), first_can_be_loop_continue);
        let new_words = reachable_parts.word_count();
        let total_words = self.reachability_cache_words;
        let old_words = match self.current_cache_mut() {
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
        let is_new = match self.current_cache_mut() {
            Some(cache) => cache.insert(&key, reachable_parts),
            None => return,
        };
        if is_new {
            self.reachability_cache_words += new_words;
        } else {
            self.reachability_cache_words =
                self.reachability_cache_words + new_words - old_words.unwrap_or(0);
        }
    }

    /// Index of a part in the reachability bit sets, assigning
    /// on first sight (Java `getReachabilityPartIndex`,
    /// identity map).
    pub fn get_reachability_part_index(&mut self, part: &GraphPartRef) -> usize {
        // Java identity map lookup (was a linear
        // ptr_eq scan over every indexed part).
        let addr = Rc::as_ptr(part).cast::<u8>() as usize;
        if let Some(index) = self.reachability_part_index_by_ptr.get(&addr).copied() {
            return index;
        }
        let index = self.reachability_part_indices.len();
        self.reachability_part_index_by_ptr.insert(addr, index);
        self.reachability_part_indices.push(part.clone());
        index
    }

    /// Invalidates all reachability caches (Java
    /// `invalidateReachabilityCache`).
    pub fn invalidate_reachability_cache(&mut self) {
        self.reachability_context = None;
        self.reachability_cache_index = None;
        self.reachability_caches.clear();
        self.reachability_part_indices.clear();
        self.reachability_part_index_by_ptr.clear();
        self.reachability_cache_words = 0;
        self.closure_words = 0;
        self.effective_contexts.clear();
        self.effective_by_hash.clear();
        self.slot_effective.clear();
        self.effective_misses.clear();
        self.closures.clear();
        self.closure_tried.clear();
        self.closure_eff_current = None;
        self.graphreach_memo.clear();
        self.graphreach_memo_refs = 0;
    }
}
