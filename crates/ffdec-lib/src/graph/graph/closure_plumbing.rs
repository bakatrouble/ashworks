// SPDX-License-Identifier: LGPL-3.0-or-later
//! Closure cache plumbing of `Graph` (split of
//! `reachability_plumbing.rs`): effective
//! context resolution, closure query/build/store with
//! LRU eviction over the total word cap.
//!
//! Storage is layered per effective context: each build
//! (seeded at a query source) appends one layer whose
//! sets are exact over its cone in its own region-local
//! slot space; queries try layers until one answers
//! exactly (set bit, or clear bit on a complete entry).

use crate::flash::base_local_data::BaseLocalData;
use crate::graph::graph::Graph;
use crate::graph::graph::reachability_cache::{
    MAX_CLOSURE_WORDS_PER_CONTEXT, MAX_CLOSURE_WORDS_TOTAL, PartBitSet, identity_addr,
};
use crate::graph::graph_part::GraphPartRef;
use crate::graph::loop_::LoopRef;
use crate::graph::throw_state::ThrowState;

impl Graph {
    /// Closure answer for `from`, when this context has a
    /// closure covering it.
    pub fn closure_contains(
        &mut self,
        local_data: &dyn BaseLocalData,
        from: &GraphPartRef,
        loops: &[LoopRef],
        throw_states: &[ThrowState],
        first_can_be_loop_continue: bool,
        part_index: usize,
    ) -> Option<bool> {
        self.prepare_closure_context(local_data, loops, throw_states)?;
        self.closure_contains_prepared(local_data, from, first_can_be_loop_continue, part_index)
    }

    /// Resolves the current effective context (setting
    /// `closure_eff_current`) for a subsequent prepared
    /// query chain (`leadsTo` prepares once, then asks
    /// closure/cache questions against the same slot).
    pub(crate) fn prepare_closure_context(
        &mut self,
        local_data: &dyn BaseLocalData,
        loops: &[LoopRef],
        throw_states: &[ThrowState],
    ) -> Option<usize> {
        self.closure_eff_current = None;
        self.prepare_reachability_cache(identity_addr(local_data), loops, throw_states);
        let slot = self.reachability_cache_index?;
        let effective = self.effective_id_for_slot(slot, local_data, loops, throw_states);
        self.closure_eff_current = Some(effective);
        Some(slot)
    }

    /// `closure_contains` after `prepare_closure_context`.
    pub(crate) fn closure_contains_prepared(
        &mut self,
        local_data: &dyn BaseLocalData,
        from: &GraphPartRef,
        first_can_be_loop_continue: bool,
        part_index: usize,
    ) -> Option<bool> {
        let effective = self.closure_eff_current?;
        let layers = self.closures.get(&effective)?;
        let mut answer: Option<bool> = None;
        for layer in layers {
            match self.closure_answer(
                local_data,
                layer,
                from,
                first_can_be_loop_continue,
                part_index,
            ) {
                // A set bit is exact in every layer; a
                // clear bit is exact only on complete
                // entries (closure_answer already yields
                // None for incomplete clears).
                Some(true) => {
                    answer = Some(true);
                    break;
                }
                Some(false) => {
                    answer = Some(false);
                }
                None => {}
            }
        }
        if answer.is_some() {
            self.closure_tick += 1;
            let tick = self.closure_tick;
            if let Some(layers) = self.closures.get_mut(&effective) {
                for layer in layers.iter_mut() {
                    layer.last_used = tick;
                }
            }
            return answer;
        }
        None
    }

    /// Effective-context id for a reachability cache slot,
    /// resolved once per slot.
    fn effective_id_for_slot(
        &mut self,
        slot: usize,
        local_data: &dyn BaseLocalData,
        loops: &[LoopRef],
        throw_states: &[ThrowState],
    ) -> usize {
        if let Some(Some(id)) = self.slot_effective.get(slot) {
            return *id;
        }
        let snapshot = crate::graph::graph::effective_context::EffectiveContext::new(
            local_data,
            loops,
            throw_states,
        );
        let hash = snapshot.hash_key();
        let found = self.effective_by_hash.get(&hash).and_then(|bucket| {
            bucket
                .iter()
                .copied()
                .find(|&candidate| self.effective_contexts[candidate] == snapshot)
        });
        let id = if let Some(position) = found {
            position
        } else {
            let id = self.effective_contexts.len();
            self.effective_contexts.push(snapshot);
            self.effective_misses.push(0);
            self.effective_by_hash.entry(hash).or_default().push(id);
            id
        };
        if self.slot_effective.len() <= slot {
            self.slot_effective.resize(slot + 1, None);
        }
        self.slot_effective[slot] = Some(id);
        id
    }

    /// Counts a `leadsTo` miss in the current effective
    /// context and returns its miss total (
    /// closure trigger); 0 when no effective context was
    /// resolved for this call.
    pub fn note_effective_miss(&mut self) -> u32 {
        match self.closure_eff_current {
            Some(effective) => {
                self.effective_misses[effective] += 1;
                self.effective_misses[effective]
            }
            None => 0,
        }
    }

    /// Builds (first time) or extends (later, for sources
    /// outside the built regions) this context's transitive
    /// closure and answers the triggering query from it
    ///. `None` declines: per-source walks remain.
    pub fn closure_build_or_extend(
        &mut self,
        local_data: &dyn BaseLocalData,
        from: &GraphPartRef,
        loops: &[LoopRef],
        throw_states: &[ThrowState],
        first_can_be_loop_continue: bool,
        part_index: usize,
    ) -> Option<bool> {
        let built = self.build_closure_for_current(
            local_data,
            from,
            loops,
            throw_states,
            first_can_be_loop_continue,
        )?;
        self.closure_answer(
            local_data,
            &built,
            from,
            first_can_be_loop_continue,
            part_index,
        )
    }

    /// Reachable bit set for `from` via this context's
    /// closure, building/extending it when the entry is
    /// outside the built regions (replaces the
    /// full `getReachableParts` walk in branch handling,
    /// `Graph.java:5409`). `None` declines to walks.
    pub fn closure_reachable_bits(
        &mut self,
        local_data: &dyn BaseLocalData,
        from: &GraphPartRef,
        loops: &[LoopRef],
        throw_states: &[ThrowState],
        first_can_be_loop_continue: bool,
    ) -> Option<PartBitSet> {
        self.closure_eff_current = None;
        self.prepare_reachability_cache(identity_addr(local_data), loops, throw_states);
        let slot = self.reachability_cache_index?;
        let effective = self.effective_id_for_slot(slot, local_data, loops, throw_states);
        self.closure_eff_current = Some(effective);
        if let Some(layers) = self.closures.get(&effective) {
            for layer in layers {
                if let Some(bits) =
                    self.closure_bits_for(local_data, layer, from, first_can_be_loop_continue)
                {
                    return Some(bits);
                }
            }
        }
        let built = self.build_closure_for_current(
            local_data,
            from,
            loops,
            throw_states,
            first_can_be_loop_continue,
        )?;
        self.closure_bits_for(local_data, &built, from, first_can_be_loop_continue)
    }

    /// Builds a new closure layer for the current
    /// effective context seeded at `seed`, stores it
    /// under the word caps, and returns the built region
    /// (the trigger query answers from it even when
    /// storage is declined). `None` on abort (marked
    /// tried).
    fn build_closure_for_current(
        &mut self,
        local_data: &dyn BaseLocalData,
        seed: &GraphPartRef,
        loops: &[LoopRef],
        throw_states: &[ThrowState],
        first_can_be_loop_continue: bool,
    ) -> Option<crate::graph::graph::reachability_cache::ClosureData> {
        let effective = self.closure_eff_current?;
        self.build_closure_for_current_as(
            effective,
            local_data,
            seed,
            loops,
            throw_states,
            first_can_be_loop_continue,
            None,
        )
    }

    /// `build_closure_for_current` for an explicit
    /// effective context (general-first subset builds
    /// pass the candidate's id + blocked-set override).
    #[expect(
        clippy::too_many_arguments,
        reason = "mirrors the leadsTo argument list; subset build kept whole"
    )]
    fn build_closure_for_current_as(
        &mut self,
        effective: usize,
        local_data: &dyn BaseLocalData,
        seed: &GraphPartRef,
        loops: &[LoopRef],
        throw_states: &[ThrowState],
        first_can_be_loop_continue: bool,
        blocked_override: Option<&[usize]>,
    ) -> Option<crate::graph::graph::reachability_cache::ClosureData> {
        if self.closure_tried.contains(&effective) {
            return None;
        }
        // Take the stored layers out while building (the
        // build borrows `&mut self` for part indexing);
        // they act as extension terminals and are put
        // back with the new layer appended on every path.
        let mut layers = self.closures.remove(&effective).unwrap_or_default();
        let existing_words: usize = layers.iter().map(|layer| layer.words).sum();
        let built = self.build_closure_region(
            local_data,
            seed,
            loops,
            throw_states,
            first_can_be_loop_continue,
            &layers,
            blocked_override,
        );
        let Some(mut built) = built else {
            self.closures.insert(effective, layers);
            self.closure_tried.insert(effective);
            return None;
        };
        // Store as a new layer unless the context would
        // exceed the per-context cap; the built region
        // still answers the triggering query.
        if existing_words + built.words > MAX_CLOSURE_WORDS_PER_CONTEXT {
            self.closures.insert(effective, layers);
            self.closure_tried.insert(effective);
            return Some(built);
        }
        let built_words = built.words;
        self.closure_tick += 1;
        built.last_used = self.closure_tick;
        self.evict_closures_for(built_words, effective);
        self.closure_words += built_words;
        layers.push(built.clone());
        self.closures.insert(effective, layers);
        Some(built)
    }

    /// Evicts least-recently-used closures of other
    /// effective contexts until `need` more words fit the
    /// total cap.
    fn evict_closures_for(&mut self, need: usize, keep_effective: usize) {
        while self.closure_words + need > MAX_CLOSURE_WORDS_TOTAL {
            let mut victim: Option<(u64, usize, usize)> = None;
            for (&effective, layers) in &self.closures {
                if effective == keep_effective {
                    continue;
                }
                let used = layers
                    .iter()
                    .map(|layer| layer.last_used)
                    .min()
                    .unwrap_or(0);
                let words: usize = layers.iter().map(|layer| layer.words).sum();
                if victim.is_none_or(|(used_best, _, _)| used < used_best) {
                    victim = Some((used, effective, words));
                }
            }
            let Some((_, effective, words)) = victim else {
                break;
            };
            self.closures.remove(&effective);
            self.closure_words -= words;
        }
    }
}
