// SPDX-License-Identifier: LGPL-3.0-or-later
//! Transitive-closure reachability priming for
//! `GraphPart.leadsTo` (FLEX-257).
//!
//! Java primes one full reachable walk per source on its
//! second query (`GraphPart.java:208-211`,
//! `getReachableParts` at `GraphPart.java:178-184`) and
//! caches the bit set per context (`Graph.java:191-204`).
//! On branchy plain-shape bodies the same context is
//! re-primed for many sources (and loop-phase contexts
//! fragment), so per-source priming walks dominate the
//! FLEX-247 path budget. This module computes the same
//! reachable sets for a whole region at once: collect the
//! effective-node region reachable from the seed (raw
//! successor/throw-target bits exactly as `hasPathTo`
//! sets them, `GraphPart.java:132-160`), condense SCCs
//! (Kosaraju), and union direct bits bottom-up over the
//! condensation DAG. Membership answers are identical to
//! the walks; blocked/dead/substituted/duplicate-region
//! cases abort the build and the caller falls back to the
//! Java per-source cache/walk unchanged.
//!
//! Accounting: one path step per effective node in the
//! built region (one node visit, as in a walk) plus one
//! per backing word of the built sets — the DP unions a
//! word row per edge, so word totals track true build
//! cost (FLEX-333; node-only charging let ~9k builds burn
//! ~20s inside a nominal budget). Aborted builds charge
//! collected nodes only (no DP ran).

use std::collections::HashMap;
use std::rc::Rc;

use crate::flash::base_local_data::BaseLocalData;
use crate::graph::fast_hasher::FastBuildHasher;
use crate::graph::graph::Graph;
use crate::graph::graph::reachability_cache::{ClosureData, PartBitSet};
use crate::graph::graph::reachability_cache::{MAX_CLOSURE_NODES, MAX_CLOSURE_WORDS_PER_CONTEXT};
use crate::graph::graph::reachability_closure_dp::{closure_sets, part_ptr};
use crate::graph::graph_part::reachability::walk_context;
use crate::graph::graph_part::{GraphPartRef, part_key};
use crate::graph::graph_target_item::target_base::add_path_steps;
use crate::graph::loop_::LoopRef;
use crate::graph::throw_state::ThrowState;

/// Outcome of resolving a raw part through `checkPart`
/// with no previous part (the `hasPathTo` call shape,
/// `GraphPart.java:102`).
pub(crate) enum Expand {
    /// `checkPart` rejected the part (`null`).
    Dead,
    /// `checkPart` returned the part itself.
    Effective(GraphPartRef),
    /// `checkPart` substituted a different part; the
    /// closure does not model substitution chains and
    /// the caller falls back to walks.
    Substituted,
}

impl Graph {
    /// Resolves `part` through `checkPart` (no prev), as
    /// `hasPathTo` does per popped node.
    pub(crate) fn expand_part(
        &self,
        local_data: &dyn BaseLocalData,
        part: &GraphPartRef,
    ) -> Expand {
        match self.check_part(local_data, None, part) {
            None => Expand::Dead,
            Some(bound) if Rc::ptr_eq(&bound, part) => Expand::Effective(bound),
            Some(_) => Expand::Substituted,
        }
    }

    /// Answers a `leadsTo` query from a built closure:
    /// dead entry -> false; blocked entry (unless
    /// `first_can_be_loop_continue`) -> false; otherwise
    /// the entry node's reachable bit (`None` when the
    /// entry is outside the built region).
    pub(crate) fn closure_answer(
        &self,
        local_data: &dyn BaseLocalData,
        closure: &ClosureData,
        from: &GraphPartRef,
        first_can_be_loop_continue: bool,
        part_index: usize,
    ) -> Option<bool> {
        match self.expand_part(local_data, from) {
            Expand::Dead => Some(false),
            Expand::Substituted => None,
            Expand::Effective(effective) => {
                let ptr = part_ptr(&effective);
                if !first_can_be_loop_continue && closure.blocked.binary_search(&ptr).is_ok() {
                    return Some(false);
                }
                closure.by_node.get(&ptr).map(|bits| bits.get(part_index))
            }
        }
    }

    /// Reachable bit set for `from` from a built closure
    /// (dead/blocked entry -> empty set; `None` when the
    /// entry is outside the built region or substituted).
    pub(crate) fn closure_bits_for(
        &self,
        local_data: &dyn BaseLocalData,
        closure: &ClosureData,
        from: &GraphPartRef,
        first_can_be_loop_continue: bool,
    ) -> Option<PartBitSet> {
        match self.expand_part(local_data, from) {
            Expand::Dead => Some(PartBitSet::new()),
            Expand::Substituted => None,
            Expand::Effective(effective) => {
                let ptr = part_ptr(&effective);
                if !first_can_be_loop_continue && closure.blocked.binary_search(&ptr).is_ok() {
                    return Some(PartBitSet::new());
                }
                closure.by_node.get(&ptr).cloned()
            }
        }
    }

    /// Builds the closure region reachable from `seed`
    /// (entry exemption per `first_can_be_loop_continue`)
    /// as `hasPathTo` reachable sets. Nodes already in
    /// `existing` act as external terminals contributing
    /// their stored sets and are not re-collected.
    /// `None` aborts (substitution, duplicate
    /// `(start, end)` identities, size caps) and the
    /// caller falls back to per-source walks.
    #[expect(
        clippy::too_many_lines,
        reason = "mirrors the Java leadsTo argument list; region collection kept whole"
    )]
    pub(crate) fn build_closure_region(
        &mut self,
        local_data: &dyn BaseLocalData,
        seed: &GraphPartRef,
        loops: &[LoopRef],
        throw_states: &[ThrowState],
        first_can_be_loop_continue: bool,
        existing: Option<&HashMap<usize, PartBitSet, FastBuildHasher>>,
    ) -> Option<ClosureData> {
        let walk_ctx = walk_context(loops, throw_states);
        let blocked = walk_ctx.blocked;
        let seed_effective = match self.expand_part(local_data, seed) {
            Expand::Substituted => return None,
            Expand::Dead => {
                return Some(ClosureData {
                    by_node: crate::graph::fast_hasher::fast_hash_map(),
                    blocked,
                    words: 0,
                    last_used: 0,
                });
            }
            Expand::Effective(effective) => effective,
        };
        if !first_can_be_loop_continue && blocked.binary_search(&part_ptr(&seed_effective)).is_ok()
        {
            return Some(ClosureData {
                by_node: crate::graph::fast_hasher::fast_hash_map(),
                blocked,
                words: 0,
                last_used: 0,
            });
        }
        // Region collection over effective nodes.
        let mut nodes: Vec<GraphPartRef> = vec![seed_effective];
        let mut node_index: HashMap<usize, usize, FastBuildHasher> =
            crate::graph::fast_hasher::fast_hash_map();
        node_index.insert(part_ptr(&nodes[0]), 0);
        let mut direct: Vec<PartBitSet> = vec![PartBitSet::new()];
        let mut adjacency: Vec<Vec<usize>> = vec![Vec::new()];
        let mut external: Vec<Vec<usize>> = vec![Vec::new()];
        let mut raw_keys: HashMap<(i32, i32), usize, FastBuildHasher> =
            crate::graph::fast_hasher::fast_hash_map();
        if !register_raw(&mut raw_keys, &nodes[0]) {
            return None;
        }
        // Expansion cache: `checkPart` per distinct raw
        // part once per build (successors repeat across
        // parents); aborted builds still count the nodes
        // collected so the budget trips on wasted work.
        let mut expand_cache: HashMap<usize, Option<GraphPartRef>, FastBuildHasher> =
            crate::graph::fast_hasher::fast_hash_map();
        expand_cache.insert(part_ptr(&nodes[0]), Some(nodes[0].clone()));
        let mut stack: Vec<usize> = vec![0];
        while let Some(index) = stack.pop() {
            let node = nodes[index].clone();
            let successors = node.borrow().next_parts.clone();
            let mut raw_successors: Vec<GraphPartRef> = successors;
            if let Some(targets) = walk_ctx.throw_targets.get(&part_key(&node)) {
                raw_successors.extend(targets.iter().cloned());
            }
            for raw in &raw_successors {
                if !register_raw(&mut raw_keys, raw) {
                    add_path_steps(u64::try_from(nodes.len()).unwrap_or(u64::MAX));
                    return None;
                }
                let bit_index = self.get_reachability_part_index(raw);
                direct[index].set(bit_index);
                let raw_ptr = part_ptr(raw);
                let cached = expand_cache.get(&raw_ptr).cloned();
                let effective = match cached {
                    Some(Some(effective)) => effective,
                    Some(None) => continue,
                    None => match self.expand_part(local_data, raw) {
                        Expand::Dead => {
                            expand_cache.insert(raw_ptr, None);
                            continue;
                        }
                        Expand::Substituted => {
                            add_path_steps(u64::try_from(nodes.len()).unwrap_or(u64::MAX));
                            return None;
                        }
                        Expand::Effective(effective) => {
                            expand_cache.insert(raw_ptr, Some(effective.clone()));
                            effective
                        }
                    },
                };
                let eff_ptr = part_ptr(&effective);
                if blocked.binary_search(&eff_ptr).is_ok() {
                    continue;
                }
                if existing.is_some_and(|known| known.contains_key(&eff_ptr)) {
                    external[index].push(eff_ptr);
                    continue;
                }
                if let Some(&known_index) = node_index.get(&eff_ptr) {
                    adjacency[index].push(known_index);
                } else {
                    if nodes.len() >= MAX_CLOSURE_NODES {
                        add_path_steps(u64::try_from(nodes.len()).unwrap_or(u64::MAX));
                        return None;
                    }
                    let new_index = nodes.len();
                    node_index.insert(eff_ptr, new_index);
                    nodes.push(effective);
                    direct.push(PartBitSet::new());
                    adjacency.push(Vec::new());
                    external.push(Vec::new());
                    adjacency[index].push(new_index);
                    stack.push(new_index);
                }
            }
        }
        let by_node = closure_sets(&direct, &adjacency, &external, existing, &nodes);
        let words = by_node.values().map(PartBitSet::word_count).sum();
        // Charge the bitset DP work actually done (FLEX-333):
        // `closure_sets` unions one backing-word row per
        // edge, so a build's true cost scales with its word
        // total, not its node count — charging nodes alone
        // let thousands of builds burn ~20s inside a ~230-step
        // charge. Aborted builds above charged collected
        // nodes only (region collection, no DP ran).
        add_path_steps(
            u64::try_from(nodes.len()).unwrap_or(u64::MAX)
                + u64::try_from(words).unwrap_or(u64::MAX),
        );
        if words > MAX_CLOSURE_WORDS_PER_CONTEXT {
            return None;
        }
        Some(ClosureData {
            by_node,
            blocked,
            words,
            last_used: 0,
        })
    }
}

/// Registers a raw part identity by `(start, end)` key;
/// false when a different identity already owns the key
/// (the walk's visited-by-key semantics would make the
/// later duplicate a no-op, which identity-node closure
/// cannot reproduce, so the build aborts).
fn register_raw(
    keys: &mut HashMap<(i32, i32), usize, FastBuildHasher>,
    part: &GraphPartRef,
) -> bool {
    let ptr = part_ptr(part);
    match keys.entry(part_key(part)) {
        std::collections::hash_map::Entry::Occupied(entry) => *entry.get() == ptr,
        std::collections::hash_map::Entry::Vacant(entry) => {
            entry.insert(ptr);
            true
        }
    }
}
