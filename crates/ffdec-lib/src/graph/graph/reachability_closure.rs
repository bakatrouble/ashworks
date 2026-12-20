// SPDX-License-Identifier: LGPL-3.0-or-later
//! Transitive-closure reachability priming for
//! `GraphPart.leadsTo`.
//!
//! Java primes one full reachable walk per source on its
//! second query (`GraphPart.java:208-211`,
//! `getReachableParts` at `GraphPart.java:178-184`) and
//! caches the bit set per context (`Graph.java:191-204`).
//! On branchy plain-shape bodies the same context is
//! re-primed for many sources (and loop-phase contexts
//! fragment), so per-source priming walks dominate the
//!  path budget. This module computes the same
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
//! cost (node-only charging let ~9k builds burn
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

/// Build abort kind for `build_closure_region` retries.
enum BuildAbort {
    /// Substitution/duplicate identities: retrying with
    /// a smaller cap cannot help.
    Structural,
    /// Stored words exceeded the per-context cap: retry
    /// with a halved node cap (truncated region).
    WordCap,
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

    /// Builds the closure region reachable from `seed`
    /// (entry exemption per `first_can_be_loop_continue`)
    /// as `hasPathTo` reachable sets. Nodes already in
    /// `existing` act as external terminals contributing
    /// their stored sets and are not re-collected.
    /// Collection truncates at `MAX_CLOSURE_NODES`: the
    /// uncollected frontier terminals mark their dependent
    /// components incomplete (clear bits unknown; see
    /// `ClosureData.incomplete`) instead of aborting.
    /// `None` aborts (substitution, duplicate
    /// `(start, end)` identities, word cap) and the
    /// caller falls back to per-source walks.
    #[expect(
        clippy::too_many_arguments,
        reason = "mirrors the Java leadsTo argument list; region collection kept whole"
    )]
    pub(crate) fn build_closure_region(
        &mut self,
        local_data: &dyn BaseLocalData,
        seed: &GraphPartRef,
        loops: &[LoopRef],
        throw_states: &[ThrowState],
        first_can_be_loop_continue: bool,
        existing: &[ClosureData],
        blocked_override: Option<&[usize]>,
    ) -> Option<ClosureData> {
        self.build_closure_region_capped(
            local_data,
            seed,
            loops,
            throw_states,
            first_can_be_loop_continue,
            existing,
            blocked_override,
            MAX_CLOSURE_NODES,
        )
        .ok()
    }

    #[expect(
        clippy::too_many_arguments,
        clippy::too_many_lines,
        reason = "mirrors the Java leadsTo argument list; region collection kept whole"
    )]
    fn build_closure_region_capped(
        &mut self,
        local_data: &dyn BaseLocalData,
        seed: &GraphPartRef,
        loops: &[LoopRef],
        throw_states: &[ThrowState],
        first_can_be_loop_continue: bool,
        existing: &[ClosureData],
        blocked_override: Option<&[usize]>,
        node_cap: usize,
    ) -> Result<ClosureData, BuildAbort> {
        let walk_ctx = walk_context(loops, throw_states);
        // `blocked_override` builds under a subset context
        // (see `closure_build_or_extend`): throw targets
        // still come from the current throw states (the
        // subset candidate shares them by construction).
        let blocked = blocked_override.map_or(walk_ctx.blocked, <[usize]>::to_vec);
        let seed_effective = match self.expand_part(local_data, seed) {
            Expand::Substituted => return Err(BuildAbort::Structural),
            Expand::Dead => {
                return Ok(ClosureData {
                    by_node: crate::graph::fast_hasher::fast_hash_map(),
                    blocked,
                    words: 0,
                    last_used: 0,
                    incomplete: crate::graph::fast_hasher::fast_hash_set(),
                    global_to_local: crate::graph::fast_hasher::fast_hash_map(),
                    local_to_global: Vec::new(),
                    expand_memo: std::cell::RefCell::new(crate::graph::fast_hasher::fast_hash_map()),
                });
            }
            Expand::Effective(effective) => effective,
        };
        if !first_can_be_loop_continue && blocked.binary_search(&part_ptr(&seed_effective)).is_ok()
        {
            return Ok(ClosureData {
                by_node: crate::graph::fast_hasher::fast_hash_map(),
                blocked,
                words: 0,
                last_used: 0,
                incomplete: crate::graph::fast_hasher::fast_hash_set(),
                global_to_local: crate::graph::fast_hasher::fast_hash_map(),
                local_to_global: Vec::new(),
                expand_memo: std::cell::RefCell::new(crate::graph::fast_hasher::fast_hash_map()),
            });
        }
        // Terminals already covered by stored layers:
        // collection stops there and the DP unions their
        // sets (translated) instead of re-expanding them.
        let mut terminal_ptrs: std::collections::HashSet<usize, FastBuildHasher> =
            crate::graph::fast_hasher::fast_hash_set();
        for layer in existing {
            terminal_ptrs.extend(layer.by_node.keys().copied());
        }
        // Region collection over effective nodes.
        let mut nodes: Vec<GraphPartRef> = vec![seed_effective];
        let mut node_index: HashMap<usize, usize, FastBuildHasher> =
            crate::graph::fast_hasher::fast_hash_map();
        node_index.insert(part_ptr(&nodes[0]), 0);
        let mut direct: Vec<PartBitSet> = vec![PartBitSet::new()];
        let mut adjacency: Vec<Vec<usize>> = vec![Vec::new()];
        let mut external: Vec<Vec<usize>> = vec![Vec::new()];
        let mut frontier: Vec<Vec<usize>> = vec![Vec::new()];
        let mut raw_keys: HashMap<(i32, i32), usize, FastBuildHasher> =
            crate::graph::fast_hasher::fast_hash_map();
        if !register_raw(&mut raw_keys, &nodes[0]) {
            return Err(BuildAbort::Structural);
        }
        // Expansion cache: `checkPart` per distinct raw
        // part once per build (successors repeat across
        // parents); aborted builds still count the nodes
        // collected so the budget trips on wasted work.
        let mut expand_cache: HashMap<usize, Option<GraphPartRef>, FastBuildHasher> =
            crate::graph::fast_hasher::fast_hash_map();
        expand_cache.insert(part_ptr(&nodes[0]), Some(nodes[0].clone()));
        // Region-local bit slots (global index -> slot):
        // DP unions only region-width rows.
        let mut slots: (HashMap<usize, usize, FastBuildHasher>, Vec<usize>) =
            (crate::graph::fast_hasher::fast_hash_map(), Vec::new());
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
                    return Err(BuildAbort::Structural);
                }
                let global_index = self.get_reachability_part_index(raw);
                let slot = crate::graph::graph::reachability_closure_dp::assign_slot(
                    &mut slots.0,
                    &mut slots.1,
                    global_index,
                );
                direct[index].set(slot);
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
                            return Err(BuildAbort::Structural);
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
                if terminal_ptrs.contains(&eff_ptr) {
                    external[index].push(eff_ptr);
                    continue;
                }
                if let Some(&known_index) = node_index.get(&eff_ptr) {
                    adjacency[index].push(known_index);
                } else if nodes.len() >= node_cap {
                    // Truncate: this successor stays a
                    // frontier terminal (its direct bit is
                    // already set above); dependents become
                    // incomplete instead of aborting.
                    frontier[index].push(eff_ptr);
                } else {
                    let new_index = nodes.len();
                    node_index.insert(eff_ptr, new_index);
                    nodes.push(effective);
                    direct.push(PartBitSet::new());
                    adjacency.push(Vec::new());
                    external.push(Vec::new());
                    frontier.push(Vec::new());
                    adjacency[index].push(new_index);
                    stack.push(new_index);
                }
            }
        }
        let (by_node, incomplete, ops) = closure_sets(
            &direct, &adjacency, &external, &frontier, existing, &mut slots, &nodes,
        );
        let words = by_node.values().map(PartBitSet::word_count).sum();
        // Charge the bitset DP work actually done:
        // `closure_sets` unions one backing-word row per
        // edge over region-local slots, so a build's true
        // cost scales with its counted operations (union
        // rows + translated external bits), not its node
        // count — charging nodes alone let thousands of
        // builds burn ~20s inside a ~230-step charge.
        // Aborted builds above charged collected nodes
        // only (region collection, no DP ran).
        add_path_steps(u64::try_from(nodes.len()).unwrap_or(u64::MAX) + ops);
        if words > MAX_CLOSURE_WORDS_PER_CONTEXT {
            return Err(BuildAbort::WordCap);
        }
        Ok(ClosureData {
            by_node,
            blocked,
            words,
            last_used: 0,
            incomplete,
            global_to_local: slots.0,
            local_to_global: slots.1,
            expand_memo: std::cell::RefCell::new(crate::graph::fast_hasher::fast_hash_map()),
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
