// SPDX-License-Identifier: LGPL-3.0-or-later
//! Reachability cache of `Graph` (split of `Graph.java`):
//! `ReachabilityCache`, `ReachabilitySourceKey`,
//! `ReachabilityContext`, and a `BitSet` stand-in (`PartBitSet`).
//!
//! Java identity semantics are preserved: cache keys compare
//! `GraphPart` by reference (`Rc::ptr_eq`), contexts compare
//! `BaseLocalData`/`Loop`/`ThrowState` by identity plus the
//! snapshotted field values, exactly as Java `equals`/`matches`
//! do. Java `System.identityHashCode` is approximated by the
//! object address (only consistency with `equals` matters
//! internally — see `Graph`).

use std::collections::{HashMap, HashSet};
use std::rc::Rc;

use crate::graph::fast_hasher::FastBuildHasher;
use crate::graph::graph_part::{GraphPartRef, part_key};
use crate::graph::loop_::LoopRef;
use crate::graph::throw_state::ThrowState;

pub use crate::graph::reachability::graph_part_bitset::GraphPartBitSet;

/// Identity address of a trait object (Java
/// `System.identityHashCode` consistency stand-in).
pub(crate) fn identity_addr<T: ?Sized>(value: &T) -> usize {
    std::ptr::addr_of!(*value).cast::<()>() as usize
}

/// Cache key: source part identity + first-can-be-loop-continue
/// flag (Java `ReachabilitySourceKey`).
#[derive(Debug)]
pub struct ReachabilitySourceKey {
    from: GraphPartRef,
    first_can_be_loop_continue: bool,
}

impl ReachabilitySourceKey {
    /// Constructs a key (Java constructor).
    #[must_use]
    pub fn new(from: GraphPartRef, first_can_be_loop_continue: bool) -> Self {
        Self {
            from,
            first_can_be_loop_continue,
        }
    }

    /// Java `equals`: same part reference and flag.
    #[must_use]
    pub fn matches(&self, other: &Self) -> bool {
        Rc::ptr_eq(&self.from, &other.from)
            && self.first_can_be_loop_continue == other.first_can_be_loop_continue
    }

    /// Hash-map key (Java `hashCode` + `equals` pair).
    #[must_use]
    pub fn cache_key(&self) -> (usize, bool) {
        (
            Rc::as_ptr(&self.from).cast::<u8>() as usize,
            self.first_can_be_loop_continue,
        )
    }
}

/// Transitive closure for one context: reachable
/// bit sets by effective-node pointer, computed once per
/// context instead of one full `hasPathTo` walk per primed
/// source (Java `GraphPart.leadsTo` primes per source,
/// `GraphPart.java:208-211` + `Graph.java:191-204` caching;
/// the closure answers the same membership queries).
#[derive(Debug, Clone)]
pub struct ClosureData {
    /// Reachable sets by effective node pointer.
    pub by_node: HashMap<usize, GraphPartBitSet, FastBuildHasher>,
    /// Blocked continue/precontinue pointers (phase-1 loops).
    pub blocked: Vec<usize>,
    /// Total backing words (cache budget accounting).
    pub words: usize,
    /// Last-use tick (LRU eviction across contexts).
    pub last_used: u64,
    /// Nodes whose reachable set is partial (their region
    /// was truncated at the node cap, or they depend on a
    /// frontier/truncated terminal): a clear bit for these
    /// nodes is unknown, not false, so queries fall back
    /// to the walk. Set bits remain exact.
    pub incomplete: HashSet<usize, FastBuildHasher>,
    /// Bit-index space of the stored sets: region-local
    /// slots (the DP unions only region-width rows instead
    /// of full graph-width rows for cone regions).
    /// Global part index -> local slot.
    pub global_to_local: HashMap<usize, usize, FastBuildHasher>,
    /// Local slot -> global part index.
    pub local_to_global: Vec<usize>,
    /// Memoized `checkPart` outcomes by raw part pointer
    /// (this layer's context fixes the finally-throw set
    /// `checkPart` reads, so outcomes are stable here).
    pub expand_memo: std::cell::RefCell<HashMap<usize, ExpandMemo, FastBuildHasher>>,
}

/// Memoized `checkPart` outcome for one raw part.
#[derive(Debug, Clone, Copy)]
pub enum ExpandMemo {
    /// `checkPart` rejected the part.
    Dead,
    /// Effective part pointer.
    Effective(usize),
    /// `checkPart` substituted a different part.
    Substituted,
}

/// Retained closures by effective-context id: one layer
/// per built seed cone (each layer's sets are exact over
/// its cone in its own slot space; queries try layers).
pub type ClosureStore = HashMap<usize, Vec<ClosureData>, FastBuildHasher>;

/// Max effective nodes in one transitive-closure build
///; larger regions keep the per-source walks.
pub const MAX_CLOSURE_NODES: usize = 1 << 13;
/// Max backing words of one context closure (~8 MiB;
/// the total retained bound below is unchanged).
pub const MAX_CLOSURE_WORDS_PER_CONTEXT: usize = 1 << 20;
/// Max total retained closure words across contexts
/// (~64 MiB; LRU-evicted beyond this).
pub const MAX_CLOSURE_WORDS_TOTAL: usize = 1 << 23;
/// Max part refs retained by the graph-reach memo
/// (cleared wholesale beyond this).
pub const MAX_GRAPHR_MEMO_REFS: usize = 1 << 20;

/// Reachability cache for one context (Java
/// `ReachabilityCache`, whose fields are Java `HashMap`/`HashSet`;
/// linear Vec scans here were O(rows) per leadsTo).
#[derive(Debug, Default)]
pub struct ReachabilityCache {
    /// Reachable sets by source key (Java `reachableBySource`).
    pub reachable_by_source: HashMap<(usize, bool), GraphPartBitSet, FastBuildHasher>,
    /// Sources already queried once (Java `queriedSources`).
    pub queried_sources: HashSet<(usize, bool), FastBuildHasher>,
}

impl ReachabilityCache {
    /// Cached reachable set for a key, if present.
    #[must_use]
    pub fn get(&self, key: &ReachabilitySourceKey) -> Option<&GraphPartBitSet> {
        self.reachable_by_source.get(&key.cache_key())
    }

    /// Marks a source as queried; true when first time (Java
    /// `queriedSources.add` result inverted by the caller).
    pub fn mark_queried(&mut self, key: &ReachabilitySourceKey) -> bool {
        self.queried_sources.insert(key.cache_key())
    }

    /// Inserts a reachable set; true when the key is new (Java
    /// `reachableBySource.put` returning null).
    pub fn insert(&mut self, key: &ReachabilitySourceKey, bits: GraphPartBitSet) -> bool {
        self.reachable_by_source
            .insert(key.cache_key(), bits)
            .is_none()
    }

    /// Number of cached rows (per-context cap).
    #[must_use]
    pub fn row_count(&self) -> usize {
        self.reachable_by_source.len()
    }

    /// Backing words cached for a key, if present.
    #[must_use]
    pub fn words_of(&self, key: &ReachabilitySourceKey) -> Option<usize> {
        self.reachable_by_source
            .get(&key.cache_key())
            .map(GraphPartBitSet::word_count)
    }
}

/// Snapshot of loop/throw state a cache is valid for (Java
/// `ReachabilityContext`).
pub struct ReachabilityContext {
    local_data_addr: usize,
    loop_objects: Vec<LoopRef>,
    loop_phases: Vec<i32>,
    loop_continues: Vec<Option<GraphPartRef>>,
    loop_pre_continues: Vec<Option<GraphPartRef>>,
    throw_state_objects: Vec<*const ()>,
    throw_state_values: Vec<i32>,
    throw_targets: Vec<Option<GraphPartRef>>,
    throwing_key_sets: Vec<HashSet<(i32, i32), FastBuildHasher>>,
}

fn opt_part_ptr_eq(a: Option<&GraphPartRef>, b: Option<&GraphPartRef>) -> bool {
    match (a, b) {
        (Some(x), Some(y)) => Rc::ptr_eq(x, y),
        (None, None) => true,
        _ => false,
    }
}

/// Whether `current` (deduped by construction, see
/// `ThrowState::add_throwing_part`) has exactly the
/// snapshot key set: length plus membership, without
/// allocating comparison sets per `matches` call.
fn throwing_keys_match(
    current: &[GraphPartRef],
    snapshot: &HashSet<(i32, i32), FastBuildHasher>,
) -> bool {
    current.len() == snapshot.len()
        && current
            .iter()
            .all(|part| snapshot.contains(&part_key(part)))
}

impl ReachabilityContext {
    /// Snapshots the context (Java constructor).
    #[must_use]
    pub fn new(local_data_addr: usize, loops: &[LoopRef], throw_states: &[ThrowState]) -> Self {
        Self {
            local_data_addr,
            loop_objects: loops.to_vec(),
            // Normalized to phase==1: has_path_to reads only
            // phase-1 blocked identities, so 0<->2 flips must
            // not fragment the cache into new contexts.
            loop_phases: loops
                .iter()
                .map(|l| i32::from(l.borrow().phase == 1))
                .collect(),
            loop_continues: loops
                .iter()
                .map(|l| l.borrow().loop_continue.clone())
                .collect(),
            loop_pre_continues: loops
                .iter()
                .map(|l| l.borrow().loop_pre_continue.clone())
                .collect(),
            throw_state_objects: throw_states
                .iter()
                .map(|ts| std::ptr::addr_of!(*ts).cast::<()>())
                .collect(),
            // Normalized to state==1: has_path_to and
            // get_reachable_parts_stop only distinguish
            // state 1 (skipped) from anything else, so other
            // flips must not fragment contexts.
            throw_state_values: throw_states
                .iter()
                .map(|ts| i32::from(ts.state == 1))
                .collect(),
            throw_targets: throw_states
                .iter()
                .map(|ts| ts.target_part.clone())
                .collect(),
            throwing_key_sets: throw_states
                .iter()
                .map(|ts| ts.throwing_parts.iter().map(part_key).collect())
                .collect(),
        }
    }

    /// Whether this context still matches (Java `matches`).
    #[must_use]
    pub fn matches(
        &self,
        local_data_addr: usize,
        loops: &[LoopRef],
        throw_states: &[ThrowState],
    ) -> bool {
        if self.local_data_addr != local_data_addr
            || loops.len() != self.loop_objects.len()
            || throw_states.len() != self.throw_state_objects.len()
        {
            return false;
        }
        for (i, loop_ref) in loops.iter().enumerate() {
            let borrowed = loop_ref.borrow();
            if !Rc::ptr_eq(loop_ref, &self.loop_objects[i])
                || i32::from(borrowed.phase == 1) != self.loop_phases[i]
                || !opt_part_ptr_eq(
                    borrowed.loop_continue.as_ref(),
                    self.loop_continues[i].as_ref(),
                )
                || !opt_part_ptr_eq(
                    borrowed.loop_pre_continue.as_ref(),
                    self.loop_pre_continues[i].as_ref(),
                )
            {
                return false;
            }
        }
        for (i, ts) in throw_states.iter().enumerate() {
            if std::ptr::addr_of!(*ts).cast::<()>() != self.throw_state_objects[i]
                || i32::from(ts.state == 1) != self.throw_state_values[i]
                || !opt_part_ptr_eq(ts.target_part.as_ref(), self.throw_targets[i].as_ref())
                || !throwing_keys_match(&ts.throwing_parts, &self.throwing_key_sets[i])
            {
                return false;
            }
        }
        true
    }

    /// Java `equals` between two contexts (snapshot comparison).
    #[must_use]
    pub fn context_equals(&self, other: &Self) -> bool {
        if self.local_data_addr != other.local_data_addr
            || self.loop_objects.len() != other.loop_objects.len()
            || self.throw_state_objects.len() != other.throw_state_objects.len()
        {
            return false;
        }
        for i in 0..self.loop_objects.len() {
            if !Rc::ptr_eq(&self.loop_objects[i], &other.loop_objects[i])
                || self.loop_phases[i] != other.loop_phases[i]
                || !opt_part_ptr_eq(
                    self.loop_continues[i].as_ref(),
                    other.loop_continues[i].as_ref(),
                )
                || !opt_part_ptr_eq(
                    self.loop_pre_continues[i].as_ref(),
                    other.loop_pre_continues[i].as_ref(),
                )
            {
                return false;
            }
        }
        for i in 0..self.throw_state_objects.len() {
            if self.throw_state_objects[i] != other.throw_state_objects[i]
                || self.throw_state_values[i] != other.throw_state_values[i]
                || !opt_part_ptr_eq(
                    self.throw_targets[i].as_ref(),
                    other.throw_targets[i].as_ref(),
                )
                || self.throwing_key_sets[i] != other.throwing_key_sets[i]
            {
                return false;
            }
        }
        true
    }
}
