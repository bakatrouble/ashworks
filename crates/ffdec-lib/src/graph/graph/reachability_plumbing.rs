// SPDX-License-Identifier: LGPL-3.0-or-later
//! Reachability cache plumbing of `Graph` (split of
//! `Graph.java`): context preparation, cache get/store, part
//! indexing, invalidation.

use std::rc::Rc;

use crate::flash::base_local_data::BaseLocalData;
use crate::graph::graph::reachability_cache::{
    PartBitSet, ReachabilityCache, ReachabilityContext, ReachabilitySourceKey, identity_addr,
};
use crate::graph::graph::{Graph, MAX_REACHABILITY_CACHE_ROWS, MAX_REACHABILITY_CONTEXTS};
use crate::graph::graph_part::GraphPartRef;
use crate::graph::loop_::LoopRef;
use crate::graph::throw_state::ThrowState;

impl Graph {
    // ---- reachability cache plumbing (Java methods) ----

    fn prepare_reachability_cache(
        &mut self,
        local_data_addr: usize,
        loops: &[LoopRef],
        throw_states: &[ThrowState],
    ) {
        let fresh = ReachabilityContext::new(local_data_addr, loops, throw_states);
        let needs_new = match &self.reachability_context {
            None => true,
            Some(current) => !current.matches(local_data_addr, loops, throw_states),
        };
        if needs_new {
            self.reachability_cache_index = self
                .reachability_caches
                .iter()
                .position(|(known, _)| known.context_equals(&fresh));
            self.reachability_context = Some(fresh);
            if self.reachability_cache_index.is_none()
                && !self.reachability_cache_full
                && self.reachability_caches.len() < MAX_REACHABILITY_CONTEXTS
            {
                self.reachability_caches.push((
                    ReachabilityContext::new(local_data_addr, loops, throw_states),
                    ReachabilityCache::default(),
                ));
                self.reachability_cache_index = Some(self.reachability_caches.len() - 1);
            }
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
        if self.reachability_cache_full {
            return false;
        }
        let key = ReachabilitySourceKey::new(from.clone(), first_can_be_loop_continue);
        match self.current_cache_mut() {
            Some(cache) => !cache.mark_queried(key),
            None => false,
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
        if self.reachability_cache_full {
            return;
        }
        let key = ReachabilitySourceKey::new(from.clone(), first_can_be_loop_continue);
        let is_new = match self.current_cache_mut() {
            Some(cache) => cache.insert(key, reachable_parts),
            None => return,
        };
        if is_new {
            self.reachability_cache_rows += 1;
        }
        if self.reachability_cache_rows >= MAX_REACHABILITY_CACHE_ROWS {
            self.reachability_cache_full = true;
        }
    }

    /// Index of a part in the reachability bit sets, assigning
    /// on first sight (Java `getReachabilityPartIndex`,
    /// identity map).
    pub fn get_reachability_part_index(&mut self, part: &GraphPartRef) -> usize {
        // Java identity map lookup (FLEX-248: was a linear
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
        self.reachability_cache_full = false;
        self.reachability_cache_rows = 0;
    }
}
