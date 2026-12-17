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
//! internally; the caches are `Vec`s scanned linearly, so hash
//! values are not consulted — see `Graph`).

use std::rc::Rc;

use crate::graph::graph_part::{GraphPartRef, part_eq};
use crate::graph::loop_::LoopRef;
use crate::graph::throw_state::ThrowState;

/// Minimal `java.util.BitSet` stand-in (set/get by index).
#[derive(Debug, Clone, Default)]
pub struct PartBitSet {
    words: Vec<u64>,
}

impl PartBitSet {
    /// Constructs an empty bit set (Java `new BitSet()`).
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Sets a bit (Java `BitSet.set`).
    pub fn set(&mut self, index: usize) {
        let word = index / 64;
        if self.words.len() <= word {
            self.words.resize(word + 1, 0);
        }
        self.words[word] |= 1u64 << (index % 64);
    }

    /// Whether a bit is set (Java `BitSet.get`).
    #[must_use]
    pub fn get(&self, index: usize) -> bool {
        match self.words.get(index / 64) {
            Some(word) => word & (1u64 << (index % 64)) != 0,
            None => false,
        }
    }
}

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
}

/// Reachability cache for one context (Java
/// `ReachabilityCache`).
#[derive(Debug, Default)]
pub struct ReachabilityCache {
    /// Reachable sets by source key (Java `reachableBySource`).
    pub reachable_by_source: Vec<(ReachabilitySourceKey, PartBitSet)>,
    /// Sources already queried once (Java `queriedSources`).
    pub queried_sources: Vec<ReachabilitySourceKey>,
}

impl ReachabilityCache {
    /// Cached reachable set for a key, if present.
    #[must_use]
    pub fn get(&self, key: &ReachabilitySourceKey) -> Option<&PartBitSet> {
        self.reachable_by_source
            .iter()
            .find(|(known, _)| known.matches(key))
            .map(|(_, bits)| bits)
    }

    /// Marks a source as queried; true when first time (Java
    /// `queriedSources.add` result inverted by the caller).
    pub fn mark_queried(&mut self, key: ReachabilitySourceKey) -> bool {
        if self.queried_sources.iter().any(|known| known.matches(&key)) {
            false
        } else {
            self.queried_sources.push(key);
            true
        }
    }

    /// Inserts a reachable set; true when the key is new (Java
    /// `reachableBySource.put` returning null).
    pub fn insert(&mut self, key: ReachabilitySourceKey, bits: PartBitSet) -> bool {
        if let Some(entry) = self
            .reachable_by_source
            .iter_mut()
            .find(|(known, _)| known.matches(&key))
        {
            entry.1 = bits;
            false
        } else {
            self.reachable_by_source.push((key, bits));
            true
        }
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
    throwing_parts: Vec<Vec<GraphPartRef>>,
}

fn opt_part_ptr_eq(a: Option<&GraphPartRef>, b: Option<&GraphPartRef>) -> bool {
    match (a, b) {
        (Some(x), Some(y)) => Rc::ptr_eq(x, y),
        (None, None) => true,
        _ => false,
    }
}

fn part_sets_equal(a: &[GraphPartRef], b: &[GraphPartRef]) -> bool {
    // Java Set.equals: same size and every element of one in the
    // other (part equality is (start,end) in this crate).
    a.len() == b.len()
        && a.iter()
            .all(|part| b.iter().any(|other| part_eq(part, other)))
}

impl ReachabilityContext {
    /// Snapshots the context (Java constructor).
    #[must_use]
    pub fn new(local_data_addr: usize, loops: &[LoopRef], throw_states: &[ThrowState]) -> Self {
        Self {
            local_data_addr,
            loop_objects: loops.to_vec(),
            loop_phases: loops.iter().map(|l| l.borrow().phase).collect(),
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
            throw_state_values: throw_states.iter().map(|ts| ts.state).collect(),
            throw_targets: throw_states
                .iter()
                .map(|ts| ts.target_part.clone())
                .collect(),
            throwing_parts: throw_states
                .iter()
                .map(|ts| ts.throwing_parts.clone())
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
                || borrowed.phase != self.loop_phases[i]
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
                || ts.state != self.throw_state_values[i]
                || !opt_part_ptr_eq(ts.target_part.as_ref(), self.throw_targets[i].as_ref())
                || !part_sets_equal(&ts.throwing_parts, &self.throwing_parts[i])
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
                || !part_sets_equal(&self.throwing_parts[i], &other.throwing_parts[i])
            {
                return false;
            }
        }
        true
    }
}
