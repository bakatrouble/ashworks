// SPDX-License-Identifier: LGPL-3.0-or-later
//! Effective `hasPathTo` context for transitive-closure
//! keying (split of `reachability_cache.rs`, FLEX-257).

use std::rc::Rc;

use crate::graph::graph_part::part_key;
use crate::graph::loop_::LoopRef;
use crate::graph::throw_state::ThrowState;

/// Effective `hasPathTo` context (FLEX-257): the inputs
/// the walk actually reads — the `checkPart` outcome
/// inputs, phase-1 blocked continue/precontinue
/// identities, and active throw target/throwing sets —
/// normalized (sorted, deduplicated, inert entries
/// dropped). Loop/throw object identities and
/// non-phase-1 loop fields are not read by `hasPathTo`
/// (`GraphPart.java:110-160`), so contexts differing
/// only in those share one transitive closure; reachable
/// bit sets (unordered) are identical. For the
/// `localData` input: with no previous part, AVM2
/// `checkPart` reads only the finally-throw part set
/// (`part_checks.rs` `check_part_impl`, prev-less fast
/// path), which branch copies share verbatim
/// (`prepareBranchLocalData` copies it), so the sorted
/// finally-throw pointers key the context instead of
/// the (per-branch-copy) object identity; a cleared
/// sub-copy therefore keys distinctly.
#[derive(Debug, PartialEq)]
pub struct EffectiveContext {
    /// Whether `localData` is AVM2 local data.
    pub avm2_local: bool,
    /// Finally-throw part pointers, sorted.
    pub finally_throw: Vec<usize>,
    /// Blocked continue/precontinue pointers, sorted.
    pub blocked: Vec<usize>,
    /// (target pointer, sorted throwing keys), sorted.
    pub throws: Vec<(usize, Vec<(i32, i32)>)>,
}

impl EffectiveContext {
    /// Normalizes the effective context from raw inputs.
    #[must_use]
    pub fn new(
        local_data: &dyn crate::flash::base_local_data::BaseLocalData,
        loops: &[LoopRef],
        throw_states: &[ThrowState],
    ) -> Self {
        let (avm2_local, finally_throw) = match local_data
            .as_any()
            .downcast_ref::<crate::flash::abc::avm2_local_data::Avm2LocalData>(
        ) {
            Some(data) => {
                let mut ptrs: Vec<usize> = data
                    .finally_throw_parts
                    .values()
                    .map(|part| Rc::as_ptr(part).cast::<u8>() as usize)
                    .collect();
                ptrs.sort_unstable();
                ptrs.dedup();
                (true, ptrs)
            }
            None => (false, Vec::new()),
        };
        let mut blocked: Vec<usize> = Vec::new();
        for loop_ref in loops {
            let borrowed = loop_ref.borrow();
            if borrowed.phase == 1 {
                for part in [&borrowed.loop_continue, &borrowed.loop_pre_continue]
                    .iter()
                    .filter_map(|slot| slot.as_ref())
                {
                    blocked.push(Rc::as_ptr(part).cast::<u8>() as usize);
                }
            }
        }
        blocked.sort_unstable();
        blocked.dedup();
        let mut throws: Vec<(usize, Vec<(i32, i32)>)> = Vec::new();
        for ts in throw_states {
            if ts.state == 1 || ts.throwing_parts.is_empty() {
                continue;
            }
            let Some(target) = &ts.target_part else {
                continue;
            };
            let mut keys: Vec<(i32, i32)> = ts.throwing_parts.iter().map(part_key).collect();
            keys.sort_unstable();
            keys.dedup();
            throws.push((Rc::as_ptr(target).cast::<u8>() as usize, keys));
        }
        throws.sort();
        throws.dedup();
        Self {
            avm2_local,
            finally_throw,
            blocked,
            throws,
        }
    }

    /// FNV-1a style bucket hash (equality authoritative).
    #[must_use]
    pub fn hash_key(&self) -> u64 {
        let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
        let mut mix = |value: u64| {
            hash ^= value;
            hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
        };
        mix(u64::from(self.avm2_local));
        mix(self.finally_throw.len() as u64);
        for ptr in &self.finally_throw {
            mix(*ptr as u64);
        }
        mix(self.blocked.len() as u64);
        for ptr in &self.blocked {
            mix(*ptr as u64);
        }
        mix(self.throws.len() as u64);
        for (target, keys) in &self.throws {
            mix(*target as u64);
            mix(keys.len() as u64);
            for (start, end) in keys {
                mix(u64::from(start.cast_unsigned()).wrapping_mul(0x9e37_79b9_7f4a_7c15));
                mix(u64::from(end.cast_unsigned()).wrapping_mul(0xc2b2_ae3d_27d4_eb4f));
            }
        }
        hash
    }
}
