// SPDX-License-Identifier: LGPL-3.0-or-later
//! Closure cache plumbing of `Graph` (split of
//! `reachability_plumbing.rs`, FLEX-257): effective
//! context resolution, closure query/build/store with
//! LRU eviction over the total word cap.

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
    /// closure covering it (FLEX-257).
    #[allow(
        clippy::too_many_arguments,
        reason = "mirrors the Java leadsTo argument list"
    )]
    pub fn closure_contains(
        &mut self,
        local_data: &dyn BaseLocalData,
        from: &GraphPartRef,
        loops: &[LoopRef],
        throw_states: &[ThrowState],
        first_can_be_loop_continue: bool,
        part_index: usize,
    ) -> Option<bool> {
        self.closure_eff_current = None;
        self.prepare_reachability_cache(identity_addr(local_data), loops, throw_states);
        let slot = self.reachability_cache_index?;
        let effective = self.effective_id_for_slot(slot, local_data, loops, throw_states);
        self.closure_eff_current = Some(effective);
        let closure_ref = self.closures.get(&effective)?;
        let answer = self.closure_answer(
            local_data,
            closure_ref,
            from,
            first_can_be_loop_continue,
            part_index,
        );
        if answer.is_some() {
            self.closure_tick += 1;
            let tick = self.closure_tick;
            if let Some(closure) = self.closures.get_mut(&effective) {
                closure.last_used = tick;
            }
        }
        answer
    }

    /// Effective-context id for a reachability cache slot,
    /// resolved once per slot (FLEX-257).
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
    /// context and returns its miss total (FLEX-257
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
    /// outside the built region) this context's transitive
    /// closure and answers the triggering query from it
    /// (FLEX-257). `None` declines: per-source walks remain.
    #[allow(
        clippy::too_many_arguments,
        reason = "mirrors the Java leadsTo argument list"
    )]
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
    /// outside the built region (FLEX-257; replaces the
    /// full `getReachableParts` walk in branch handling,
    /// `Graph.java:5409`). `None` declines to walks.
    #[allow(
        clippy::too_many_arguments,
        reason = "mirrors the Java leadsTo argument list"
    )]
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
        if let Some(closure) = self.closures.get(&effective)
            && let Some(bits) =
                self.closure_bits_for(local_data, closure, from, first_can_be_loop_continue)
        {
            return Some(bits);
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

    /// Builds/extends the current effective context's
    /// closure seeded at `seed`, stores/merges it under
    /// the word caps, and returns the built region (the
    /// trigger query answers from it even when storage is
    /// declined). `None` on abort (marked tried).
    #[allow(
        clippy::too_many_arguments,
        reason = "mirrors the Java leadsTo argument list"
    )]
    fn build_closure_for_current(
        &mut self,
        local_data: &dyn BaseLocalData,
        seed: &GraphPartRef,
        loops: &[LoopRef],
        throw_states: &[ThrowState],
        first_can_be_loop_continue: bool,
    ) -> Option<crate::graph::graph::reachability_cache::ClosureData> {
        let effective = self.closure_eff_current?;
        if self.closure_tried.contains(&effective) {
            return None;
        }
        // Take the existing closure out while building the
        // extension region (avoids cloning its whole map
        // per build); it is put back below on every path.
        let mut existing_closure = self.closures.remove(&effective);
        let existing_words = existing_closure.as_ref().map_or(0, |closure| closure.words);
        let built = self.build_closure_region(
            local_data,
            seed,
            loops,
            throw_states,
            first_can_be_loop_continue,
            existing_closure.as_ref().map(|closure| &closure.by_node),
        );
        let Some(mut built) = built else {
            if let Some(existing) = existing_closure {
                self.closures.insert(effective, existing);
            }
            self.closure_tried.insert(effective);
            return None;
        };
        // Store/merge unless the merged closure would
        // exceed the per-context cap; the built region
        // still answers the triggering query.
        let merged_words = existing_words + built.words;
        if merged_words > MAX_CLOSURE_WORDS_PER_CONTEXT {
            if let Some(existing) = existing_closure {
                self.closures.insert(effective, existing);
            }
            self.closure_tried.insert(effective);
            return Some(built);
        }
        let built_words = built.words;
        self.closure_tick += 1;
        built.last_used = self.closure_tick;
        self.evict_closures_for(built_words, effective);
        if let Some(mut existing) = existing_closure.take() {
            existing.by_node.extend(built.by_node.clone());
            existing.words = merged_words;
            existing.last_used = self.closure_tick;
            self.closure_words += built_words;
            self.closures.insert(effective, existing);
        } else {
            self.closure_words += built_words;
            self.closures.insert(effective, built.clone());
        }
        Some(built)
    }

    /// Evicts least-recently-used closures of other
    /// effective contexts until `need` more words fit the
    /// total cap (FLEX-257).
    fn evict_closures_for(&mut self, need: usize, keep_effective: usize) {
        while self.closure_words + need > MAX_CLOSURE_WORDS_TOTAL {
            let mut victim: Option<(u64, usize, usize)> = None;
            for (&effective, closure) in &self.closures {
                if effective == keep_effective {
                    continue;
                }
                if victim.is_none_or(|(used, _, _)| closure.last_used < used) {
                    victim = Some((closure.last_used, effective, closure.words));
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
