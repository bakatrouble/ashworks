// SPDX-License-Identifier: LGPL-3.0-or-later
//! Reachability/closure cache state of the translation
//! context (split out of `GraphContext`): plain data
//! threaded through the `reachability*` free functions.

use crate::graph::fast_hasher::{FastBuildHasher, fast_hash_map};
use crate::graph::graph_part::GraphPartRef;

use super::graphreach_memo;
use super::reachability_cache::{ClosureStore, ReachabilityCache, ReachabilityContext};
use super::reachable_parts;
use crate::graph::structure::effective_context;

/// Reachability caches, closure store and memo tables
/// carried by `GraphContext` (behavior lives in the
/// `reachability*` part-files).
pub struct ReachabilityState {
    pub(crate) reachability_caches: Vec<(ReachabilityContext, ReachabilityCache)>,
    pub(crate) reachability_cache_index: Option<usize>,
    pub(crate) reachability_context: Option<ReachabilityContext>,
    pub(crate) reachability_part_indices: Vec<GraphPartRef>,
    /// Pointer -> index mirror of `reachability_part_indices`
    /// (Java identity map); the vec keeps the parts alive so
    /// addresses stay unique while indexed.
    pub(crate) reachability_part_index_by_ptr:
        std::collections::HashMap<usize, usize, FastBuildHasher>,
    pub(crate) reachability_cache_words: usize,
    /// Monotone tick for closure LRU eviction.
    pub(crate) closure_tick: u64,
    /// Total backing words of retained closures.
    pub(crate) closure_words: usize,
    /// Effective contexts for closures, by id.
    pub(crate) effective_contexts: Vec<effective_context::EffectiveContext>,
    /// Effective-context ids by snapshot hash.
    pub(crate) effective_by_hash: std::collections::HashMap<u64, Vec<usize>, FastBuildHasher>,
    /// Effective-context id per reachability cache slot,
    /// resolved lazily.
    pub(crate) slot_effective: Vec<Option<usize>>,
    /// `leadsTo` misses per effective context.
    pub(crate) effective_misses: Vec<u32>,
    /// Transitive closures by effective-context id.
    pub(crate) closures: ClosureStore,
    /// Effective contexts whose closure build aborted.
    pub(crate) closure_tried: std::collections::HashSet<usize, FastBuildHasher>,
    /// Effective-context id of the current `leadsTo` call.
    pub(crate) closure_eff_current: Option<usize>,
    /// Memoized `Graph.getReachableParts` results.
    pub(crate) graphreach_memo: graphreach_memo::GraphReachMemo,
    /// Part refs retained in the graph-reach memo.
    pub(crate) graphreach_memo_refs: usize,
    /// Memoized `getCommonPart` results by query key.
    pub(crate) common_part_cache: std::collections::HashMap<
        reachable_parts::CommonPartKey,
        (Vec<GraphPartRef>, Option<GraphPartRef>),
        FastBuildHasher,
    >,
}

impl ReachabilityState {
    #[must_use]
    pub fn new() -> Self {
        Self {
            reachability_caches: Vec::new(),
            reachability_cache_index: None,
            reachability_context: None,
            reachability_part_indices: Vec::new(),
            reachability_part_index_by_ptr: fast_hash_map(),
            reachability_cache_words: 0,
            closure_tick: 0,
            closure_words: 0,
            effective_contexts: Vec::new(),
            effective_by_hash: fast_hash_map(),
            slot_effective: Vec::new(),
            effective_misses: Vec::new(),
            closures: fast_hash_map(),
            closure_tried: std::collections::HashSet::default(),
            closure_eff_current: None,
            graphreach_memo: fast_hash_map(),
            graphreach_memo_refs: 0,
            common_part_cache: fast_hash_map(),
        }
    }
}

impl Default for ReachabilityState {
    fn default() -> Self {
        Self::new()
    }
}
