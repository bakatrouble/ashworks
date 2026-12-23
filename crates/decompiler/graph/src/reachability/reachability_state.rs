// SPDX-License-Identifier: LGPL-3.0-or-later
//! Reachability/closure cache state of the translation
//! context (split out of `GraphContext`): plain data
//! threaded through the `reachability*` free functions.

use crate::graph_part::GraphPartRef;
use ffdec_swf::fast_hasher::{FastBuildHasher, fast_hash_map};

use super::graphreach_memo;
use super::reachability_cache::{ClosureStore, ReachabilityCache, ReachabilityContext};
use super::reachable_parts;
use crate::structure::effective_context;

/// Reachability caches, closure store and memo tables
/// carried by `GraphContext` (behavior lives in the
/// `reachability*` part-files).
pub struct ReachabilityState {
    pub reachability_caches: Vec<(ReachabilityContext, ReachabilityCache)>,
    pub reachability_cache_index: Option<usize>,
    pub reachability_context: Option<ReachabilityContext>,
    pub reachability_part_indices: Vec<GraphPartRef>,
    /// Pointer -> index mirror of `reachability_part_indices`
    /// (Java identity map); the vec keeps the parts alive so
    /// addresses stay unique while indexed.
    pub reachability_part_index_by_ptr: std::collections::HashMap<usize, usize, FastBuildHasher>,
    pub reachability_cache_words: usize,
    /// Monotone tick for closure LRU eviction.
    pub closure_tick: u64,
    /// Total backing words of retained closures.
    pub closure_words: usize,
    /// Effective contexts for closures, by id.
    pub effective_contexts: Vec<effective_context::EffectiveContext>,
    /// Effective-context ids by snapshot hash.
    pub effective_by_hash: std::collections::HashMap<u64, Vec<usize>, FastBuildHasher>,
    /// Effective-context id per reachability cache slot,
    /// resolved lazily.
    pub slot_effective: Vec<Option<usize>>,
    /// `leadsTo` misses per effective context.
    pub effective_misses: Vec<u32>,
    /// Transitive closures by effective-context id.
    pub closures: ClosureStore,
    /// Effective contexts whose closure build aborted.
    pub closure_tried: std::collections::HashSet<usize, FastBuildHasher>,
    /// Effective-context id of the current `leadsTo` call.
    pub closure_eff_current: Option<usize>,
    /// Memoized `Graph.getReachableParts` results.
    pub graphreach_memo: graphreach_memo::GraphReachMemo,
    /// Part refs retained in the graph-reach memo.
    pub graphreach_memo_refs: usize,
    /// Memoized `getCommonPart` results by query key.
    pub common_part_cache: std::collections::HashMap<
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
