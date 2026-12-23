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
use crate::graph::GraphContext;
use crate::graph::fast_hasher::FastBuildHasher;
use crate::graph::fast_hasher::fast_hash_map;
use crate::graph::fast_hasher::fast_hash_set;
use crate::graph::graph_part::reachability::{WalkContext, walk_context};
use crate::graph::graph_part::{GraphPartRef, part_key};
use crate::graph::graph_target_item::target_base::add_path_steps;
use crate::graph::hooks::hooks_dispatch::check_part;
use crate::graph::loop_::LoopRef;
use crate::graph::reachability::reachability_cache::{ClosureData, GraphPartBitSet};
use crate::graph::reachability::reachability_cache::{
    MAX_CLOSURE_NODES, MAX_CLOSURE_WORDS_PER_CONTEXT,
};
use crate::graph::reachability::reachability_closure_dp::assign_slot;
use crate::graph::reachability::reachability_closure_dp::{closure_sets, graph_part_ptr};
use crate::graph::reachability::reachability_plumbing::get_reachability_part_index;
use crate::graph::throw_state::ThrowState;
use std::collections::hash_map::Entry;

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

pub(crate) fn expand_part_closure(
    graph: &GraphContext,
    local_data: &dyn BaseLocalData,
    part: &GraphPartRef,
) -> Expand {
    match check_part(graph, local_data, None, part) {
        None => Expand::Dead,
        Some(bound) if Rc::ptr_eq(&bound, part) => Expand::Effective(bound),
        Some(_) => Expand::Substituted,
    }
}

/// Arguments for [`build_closure_region`].
pub(crate) struct BuildClosureRegionInputs<'a> {
    pub graph: &'a mut GraphContext,
    pub local_data: &'a dyn BaseLocalData,
    pub seed: &'a GraphPartRef,
    pub loops: &'a [LoopRef],
    pub throw_states: &'a [ThrowState],
    pub first_can_be_loop_continue: bool,
    pub existing: &'a [ClosureData],
    pub blocked_override: Option<&'a [usize]>,
}

pub(crate) fn build_closure_region(args: BuildClosureRegionInputs) -> Option<ClosureData> {
    let BuildClosureRegionInputs {
        graph,
        local_data,
        seed,
        loops,
        throw_states,
        first_can_be_loop_continue,
        existing,
        blocked_override,
    } = args;
    build_closure_region_capped(
        graph,
        &BuildClosureRegionCappedInputs {
            local_data,
            seed,
            loops,
            throw_states,
            first_can_be_loop_continue,
            existing,
            blocked_override,
            node_cap: MAX_CLOSURE_NODES,
        },
    )
    .ok()
}

/// Read-only inputs of [`build_closure_region_capped`].
struct BuildClosureRegionCappedInputs<'a> {
    pub local_data: &'a dyn BaseLocalData,
    pub seed: &'a GraphPartRef,
    pub loops: &'a [LoopRef],
    pub throw_states: &'a [ThrowState],
    pub first_can_be_loop_continue: bool,
    pub existing: &'a [ClosureData],
    pub blocked_override: Option<&'a [usize]>,
    pub node_cap: usize,
}

/// Empty closure result for dead/blocked seeds.
fn empty_closure(blocked: Vec<usize>) -> ClosureData {
    ClosureData {
        by_node: fast_hash_map(),
        blocked,
        words: 0,
        last_used: 0,
        incomplete: fast_hash_set(),
        global_to_local: fast_hash_map(),
        local_to_global: Vec::new(),
        expand_memo: std::cell::RefCell::new(fast_hash_map()),
    }
}

/// Region-collection walk state.
struct RegionCollect<'a> {
    graph: &'a mut GraphContext,
    local_data: &'a dyn BaseLocalData,
    walk_ctx: &'a WalkContext,
    blocked: &'a [usize],
    node_cap: usize,
    terminal_ptrs: std::collections::HashSet<usize, FastBuildHasher>,
    nodes: Vec<GraphPartRef>,
    node_index: HashMap<usize, usize, FastBuildHasher>,
    direct: Vec<GraphPartBitSet>,
    adjacency: Vec<Vec<usize>>,
    external: Vec<Vec<usize>>,
    frontier: Vec<Vec<usize>>,
    raw_keys: HashMap<(i32, i32), usize, FastBuildHasher>,
    expand_cache: HashMap<usize, Option<GraphPartRef>, FastBuildHasher>,
    slots: (HashMap<usize, usize, FastBuildHasher>, Vec<usize>),
    stack: Vec<usize>,
}

impl<'a> RegionCollect<'a> {
    /// Creates an empty collection walk.
    fn new(
        graph: &'a mut GraphContext,
        local_data: &'a dyn BaseLocalData,
        walk_ctx: &'a WalkContext,
        blocked: &'a [usize],
        existing: &[ClosureData],
        node_cap: usize,
    ) -> Self {
        let mut terminal_ptrs: std::collections::HashSet<usize, FastBuildHasher> = fast_hash_set();
        for layer in existing {
            terminal_ptrs.extend(layer.by_node.keys().copied());
        }
        Self {
            graph,
            local_data,
            walk_ctx,
            blocked,
            node_cap,
            terminal_ptrs,
            nodes: Vec::new(),
            node_index: fast_hash_map(),
            direct: Vec::new(),
            adjacency: Vec::new(),
            external: Vec::new(),
            frontier: Vec::new(),
            raw_keys: fast_hash_map(),
            expand_cache: fast_hash_map(),
            slots: (fast_hash_map(), Vec::new()),
            stack: Vec::new(),
        }
    }

    /// Collects the effective-node region from the seed.
    fn collect(&mut self, seed_effective: GraphPartRef) -> Result<(), BuildAbort> {
        self.nodes = vec![seed_effective];
        self.node_index.insert(graph_part_ptr(&self.nodes[0]), 0);
        self.direct = vec![GraphPartBitSet::new()];
        self.adjacency = vec![Vec::new()];
        self.external = vec![Vec::new()];
        self.frontier = vec![Vec::new()];
        if !register_raw(&mut self.raw_keys, &self.nodes[0]) {
            return Err(BuildAbort::Structural);
        }
        // Expansion cache: `checkPart` per distinct raw
        // part once per build (successors repeat across
        // parents); aborted builds still count the nodes
        // collected so the budget trips on wasted work.
        self.expand_cache
            .insert(graph_part_ptr(&self.nodes[0]), Some(self.nodes[0].clone()));
        self.stack = vec![0];
        while let Some(index) = self.stack.pop() {
            let node = self.nodes[index].clone();
            let mut raw_successors = node.borrow().next_parts.clone();
            if let Some(targets) = self.walk_ctx.throw_targets.get(&part_key(&node)) {
                raw_successors.extend(targets.iter().cloned());
            }
            for raw in &raw_successors {
                self.visit(index, raw)?;
            }
        }
        Ok(())
    }

    /// Visits one raw successor of node `index`.
    fn visit(&mut self, index: usize, raw: &GraphPartRef) -> Result<(), BuildAbort> {
        if !register_raw(&mut self.raw_keys, raw) {
            add_path_steps(u64::try_from(self.nodes.len()).unwrap_or(u64::MAX));
            return Err(BuildAbort::Structural);
        }
        let global_index = get_reachability_part_index(self.graph, raw);
        let slot = assign_slot(&mut self.slots.0, &mut self.slots.1, global_index);
        self.direct[index].set(slot);
        let raw_ptr = graph_part_ptr(raw);
        let cached = self.expand_cache.get(&raw_ptr).cloned();
        let effective = match cached {
            Some(Some(effective)) => effective,
            Some(None) => return Ok(()),
            None => match expand_part_closure(self.graph, self.local_data, raw) {
                Expand::Dead => {
                    self.expand_cache.insert(raw_ptr, None);
                    return Ok(());
                }
                Expand::Substituted => {
                    add_path_steps(u64::try_from(self.nodes.len()).unwrap_or(u64::MAX));
                    return Err(BuildAbort::Structural);
                }
                Expand::Effective(effective) => {
                    self.expand_cache.insert(raw_ptr, Some(effective.clone()));
                    effective
                }
            },
        };
        let eff_ptr = graph_part_ptr(&effective);
        if self.blocked.binary_search(&eff_ptr).is_ok() {
            return Ok(());
        }
        if self.terminal_ptrs.contains(&eff_ptr) {
            self.external[index].push(eff_ptr);
            return Ok(());
        }
        if let Some(&known_index) = self.node_index.get(&eff_ptr) {
            self.adjacency[index].push(known_index);
        } else if self.nodes.len() >= self.node_cap {
            // Truncate: this successor stays a
            // self.frontier terminal (its self.direct bit is
            // already set above); dependents become
            // incomplete instead of aborting.
            self.frontier[index].push(eff_ptr);
        } else {
            let new_index = self.nodes.len();
            self.node_index.insert(eff_ptr, new_index);
            self.nodes.push(effective);
            self.direct.push(GraphPartBitSet::new());
            self.adjacency.push(Vec::new());
            self.external.push(Vec::new());
            self.frontier.push(Vec::new());
            self.adjacency[index].push(new_index);
            self.stack.push(new_index);
        }
        Ok(())
    }
}

fn build_closure_region_capped(
    graph: &mut GraphContext,
    inputs: &BuildClosureRegionCappedInputs<'_>,
) -> Result<ClosureData, BuildAbort> {
    let local_data = inputs.local_data;
    let seed = inputs.seed;
    let loops = inputs.loops;
    let throw_states = inputs.throw_states;
    let first_can_be_loop_continue = inputs.first_can_be_loop_continue;
    let existing = inputs.existing;
    let blocked_override = inputs.blocked_override;
    let node_cap = inputs.node_cap;
    let walk_ctx = walk_context(loops, throw_states);
    // `blocked_override` builds under a subset context
    // (see `closure_build_or_extend`): throw targets
    // still come from the current throw states (the
    // subset candidate shares them by construction).
    let blocked = blocked_override.map_or(walk_ctx.blocked.clone(), <[usize]>::to_vec);
    let seed_effective = match expand_part_closure(graph, local_data, seed) {
        Expand::Substituted => return Err(BuildAbort::Structural),
        Expand::Dead => return Ok(empty_closure(blocked)),
        Expand::Effective(effective) => effective,
    };
    if !first_can_be_loop_continue
        && blocked
            .binary_search(&graph_part_ptr(&seed_effective))
            .is_ok()
    {
        return Ok(empty_closure(blocked));
    }
    let mut collect =
        RegionCollect::new(graph, local_data, &walk_ctx, &blocked, existing, node_cap);
    collect.collect(seed_effective)?;
    let (by_node, incomplete, ops) = closure_sets(
        &collect.direct,
        &collect.adjacency,
        &collect.external,
        &collect.frontier,
        existing,
        &mut collect.slots,
        &collect.nodes,
    );
    let words = by_node.values().map(GraphPartBitSet::word_count).sum();
    // Charge the bitset DP work actually done:
    // `closure_sets` unions one backing-word row per
    // edge over region-local slots, so a build's true
    // cost scales with its counted operations (union
    // rows + translated external bits), not its node
    // count — charging nodes alone let thousands of
    // builds burn ~20s inside a ~230-step charge.
    // Aborted builds above charged collected nodes
    // only (region collection, no DP ran).
    add_path_steps(u64::try_from(collect.nodes.len()).unwrap_or(u64::MAX) + ops);
    if words > MAX_CLOSURE_WORDS_PER_CONTEXT {
        return Err(BuildAbort::WordCap);
    }
    let slots = collect.slots;
    Ok(ClosureData {
        by_node,
        blocked,
        words,
        last_used: 0,
        incomplete,
        global_to_local: slots.0,
        local_to_global: slots.1,
        expand_memo: std::cell::RefCell::new(fast_hash_map()),
    })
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
    let ptr = graph_part_ptr(part);
    match keys.entry(part_key(part)) {
        Entry::Occupied(entry) => *entry.get() == ptr,
        Entry::Vacant(entry) => {
            entry.insert(ptr);
            true
        }
    }
}
