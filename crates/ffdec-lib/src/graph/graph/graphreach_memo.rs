// SPDX-License-Identifier: LGPL-3.0-or-later
//! Memoization for `Graph.getReachableParts`
//! (`Graph.java:602-706`, ported in `reachability.rs`).
//!
//! Java recomputes the reachable set on every call; the
//! port's FLEX-247 budget counts each walk's node visits,
//! and repeated calls dominate plain bodies (FLEX-257).
//! Results are memoised per *effective* input snapshot:
//! the walk reads `localData` (identity, via hooks),
//! each loop's phase-1 flag and continue/break/precontinue
//! identities, and each throw state's skipped flag, target
//! and throwing-part set (`Graph.java:632-666`). Loop and
//! throw-state *object* identities are not read, and
//! loops with no continuation parts plus
//! skipped/empty/targetless throw states are inert for
//! this walk, so snapshots drop those (and exact
//! duplicates, keeping order, which the walk does read
//! for last-matching-continue and target queue order) —
//! contexts differing only inertly share one memo entry,
//! exactly as FLEX-252 normalized the `leadsTo` context
//! keys. The
//! walk's `reachableMark` scratch is reset before a hit
//! answers (the walk resets it per node); when a reset
//! cannot be taken (loop borrowed by an enclosing
//! frame) the memo is bypassed and the walk runs as
//! before.

use std::rc::Rc;

use crate::flash::base_local_data::BaseLocalData;
use crate::graph::graph::Graph;
use crate::graph::graph::reachability_cache::MAX_GRAPHR_MEMO_REFS;
use crate::graph::graph_part::{GraphPartRef, part_key};
use crate::graph::loop_::LoopRef;
use crate::graph::throw_state::ThrowState;

/// Effective loop tuple: (phase-1, continue ptr, break
/// ptr, precontinue ptr); 0 = absent.
type LoopTuple = (bool, usize, usize, usize);
/// Effective throw tuple: (target ptr, sorted throwing
/// part keys).
type ThrowTuple = (usize, Vec<(i32, i32)>);

/// Normalized snapshot of the loop/throw inputs one
/// memoized reachable set is valid for. The `localData`
/// inputs are the fields the prev-taking `checkPart`
/// reads with null output (`part_checks.rs`
/// `check_part_impl`): AVM2-typed flag, `inGetLoops`,
/// finally-throw parts, ignored-switch parts and
/// finally-jump pairs. Branch copies share those sets
/// verbatim, so contexts merge across copies (object
/// identity would fragment per copy); a cleared
/// sub-copy keys distinctly. Mutations of these fields
/// accompany `invalidate_reachability_cache`, which
/// clears this memo too.
#[derive(Debug, PartialEq)]
pub struct GraphReachSnapshot {
    avm2_local: bool,
    in_get_loops: bool,
    finally_throw: Vec<usize>,
    ignored_switches: Vec<usize>,
    finally_jumps: Vec<(usize, usize)>,
    loops: Vec<LoopTuple>,
    throws: Vec<ThrowTuple>,
}

/// Memo store: snapshot hash -> (snapshot, results by
/// (source ptr, sorted stop ptrs)) buckets (FLEX-257).
pub type GraphReachMemo = std::collections::HashMap<
    u64,
    Vec<(
        GraphReachSnapshot,
        std::collections::HashMap<
            (usize, Vec<usize>),
            Vec<GraphPartRef>,
            crate::graph::fast_hasher::FastBuildHasher,
        >,
    )>,
    crate::graph::fast_hasher::FastBuildHasher,
>;

fn part_ptr(part: &GraphPartRef) -> usize {
    Rc::as_ptr(part).cast::<u8>() as usize
}

fn opt_ptr(slot: Option<&GraphPartRef>) -> usize {
    slot.map_or(0, part_ptr)
}

/// Sorted, deduplicated part pointers (set snapshots).
fn sorted_ptrs<'a>(parts: impl Iterator<Item = &'a GraphPartRef>) -> Vec<usize> {
    let mut ptrs: Vec<usize> = parts.map(part_ptr).collect();
    ptrs.sort_unstable();
    ptrs.dedup();
    ptrs
}

/// Normalizes loop/throw inputs to effective tuples
/// (inert entries and exact duplicates dropped, order
/// kept; throwing keys sorted within each state, as the
/// walk only looks them up by key).
fn normalize(
    local_data: &dyn BaseLocalData,
    loops: &[LoopRef],
    throw_states: &[ThrowState],
) -> GraphReachSnapshot {
    let (avm2_local, in_get_loops, finally_throw, ignored_switches, finally_jumps) =
        match local_data
            .as_any()
            .downcast_ref::<crate::flash::abc::avm2_local_data::Avm2LocalData>()
        {
            Some(data) => (
                true,
                data.in_get_loops,
                sorted_ptrs(data.finally_throw_parts.values()),
                sorted_ptrs(data.ignored_switches.values()),
                data.finally_jumps
                    .iter()
                    .map(|(source, target)| (part_ptr(source), part_ptr(target)))
                    .collect(),
            ),
            None => (false, false, Vec::new(), Vec::new(), Vec::new()),
        };
    // Dedup via hash mirrors (FLEX-335): linear contains
    // made normalize quadratic in loop/throw counts, and
    // normalize runs per memo query. Order kept (walk
    // reads it); sets only track already-emitted tuples.
    let mut loop_tuples: Vec<LoopTuple> = Vec::new();
    let mut seen_loops: std::collections::HashSet<
        LoopTuple,
        crate::graph::fast_hasher::FastBuildHasher,
    > = std::collections::HashSet::default();
    for loop_ref in loops {
        let borrowed = loop_ref.borrow();
        if borrowed.loop_continue.is_none()
            && borrowed.loop_break.is_none()
            && borrowed.loop_pre_continue.is_none()
        {
            continue;
        }
        let tuple = (
            borrowed.phase == 1,
            opt_ptr(borrowed.loop_continue.as_ref()),
            opt_ptr(borrowed.loop_break.as_ref()),
            opt_ptr(borrowed.loop_pre_continue.as_ref()),
        );
        if seen_loops.insert(tuple) {
            loop_tuples.push(tuple);
        }
    }
    let mut throw_tuples: Vec<ThrowTuple> = Vec::new();
    let mut seen_throws: std::collections::HashSet<
        (usize, u64),
        crate::graph::fast_hasher::FastBuildHasher,
    > = std::collections::HashSet::default();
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
        let tuple = (part_ptr(target), keys);
        // Hash prefilter: full tuple equality still decides
        // (collisions fall through to the linear contains).
        let fingerprint = tuple.1.iter().fold(0xcbf2_9ce4_8422_2325u64, |hash, key| {
            (hash ^ u64::from(key.0.cast_unsigned())).wrapping_mul(0x0000_0100_0000_01b3)
                ^ u64::from(key.1.cast_unsigned())
        });
        if seen_throws.contains(&(tuple.0, fingerprint)) && throw_tuples.contains(&tuple) {
            continue;
        }
        seen_throws.insert((tuple.0, fingerprint));
        if !throw_tuples.contains(&tuple) {
            throw_tuples.push(tuple);
        }
    }
    GraphReachSnapshot {
        avm2_local,
        in_get_loops,
        finally_throw,
        ignored_switches,
        finally_jumps,
        loops: loop_tuples,
        throws: throw_tuples,
    }
}

/// FNV-1a style hash of a normalized snapshot (bucket
/// key only; equality is authoritative).
fn snapshot_hash(snapshot: &GraphReachSnapshot) -> u64 {
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    let mut mix = |value: u64| {
        hash ^= value;
        hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
    };
    mix(u64::from(snapshot.avm2_local));
    mix(u64::from(snapshot.in_get_loops));
    mix(snapshot.finally_throw.len() as u64);
    for ptr in &snapshot.finally_throw {
        mix(*ptr as u64);
    }
    mix(snapshot.ignored_switches.len() as u64);
    for ptr in &snapshot.ignored_switches {
        mix(*ptr as u64);
    }
    mix(snapshot.finally_jumps.len() as u64);
    for (source, target) in &snapshot.finally_jumps {
        mix(*source as u64);
        mix(*target as u64);
    }
    mix(snapshot.loops.len() as u64);
    for (phase1, continue_ptr, break_ptr, pre_ptr) in &snapshot.loops {
        mix(u64::from(*phase1));
        mix(*continue_ptr as u64);
        mix(*break_ptr as u64);
        mix(*pre_ptr as u64);
    }
    mix(snapshot.throws.len() as u64);
    for (target_ptr, keys) in &snapshot.throws {
        mix(*target_ptr as u64);
        mix(keys.len() as u64);
        for (start, end) in keys {
            mix(u64::from(start.cast_unsigned()).wrapping_mul(0x9e37_79b9_7f4a_7c15));
            mix(u64::from(end.cast_unsigned()).wrapping_mul(0xc2b2_ae3d_27d4_eb4f));
        }
    }
    hash
}

/// Memo key within one snapshot: source identity and
/// sorted stop-part identities.
fn memo_key(source: &GraphPartRef, stop_parts: &[GraphPartRef]) -> (usize, Vec<usize>) {
    let mut stops: Vec<usize> = stop_parts.iter().map(part_ptr).collect();
    stops.sort_unstable();
    stops.dedup();
    (part_ptr(source), stops)
}

impl Graph {
    /// Memoized reachable parts for this exact effective
    /// input snapshot, if computed (FLEX-257). Resets
    /// loop reachable marks best-effort first (as the
    /// walk's first node does); bails to `None` when a
    /// loop is borrowed so the walk keeps its exact
    /// behavior.
    pub fn graphreach_memo_get(
        &mut self,
        local_data: &dyn BaseLocalData,
        part: &GraphPartRef,
        loops: &[LoopRef],
        throw_states: &[ThrowState],
        stop_parts: &[GraphPartRef],
    ) -> Option<Vec<GraphPartRef>> {
        for loop_ref in loops {
            match loop_ref.try_borrow_mut() {
                Ok(mut borrowed) => borrowed.reachable_mark = 0,
                Err(_) => return None,
            }
        }
        let snapshot = normalize(local_data, loops, throw_states);
        let hash = snapshot_hash(&snapshot);
        let key = memo_key(part, stop_parts);
        let bucket = self.graphreach_memo.get(&hash)?;
        for (known, entries) in bucket {
            if *known == snapshot
                && let Some(result) = entries.get(&key)
            {
                return Some(result.clone());
            }
        }
        None
    }

    /// Stores a reachable result under the normalized
    /// input snapshot (FLEX-257); clears the memo
    /// wholesale when the retained-ref cap would be
    /// exceeded.
    pub fn graphreach_memo_insert(
        &mut self,
        local_data: &dyn BaseLocalData,
        part: &GraphPartRef,
        loops: &[LoopRef],
        throw_states: &[ThrowState],
        stop_parts: &[GraphPartRef],
        result: &[GraphPartRef],
    ) {
        if result.len() > MAX_GRAPHR_MEMO_REFS {
            return;
        }
        if self.graphreach_memo_refs + result.len() > MAX_GRAPHR_MEMO_REFS
            || self.graphreach_memo.len() > 4096
        {
            self.graphreach_memo.clear();
            self.graphreach_memo_refs = 0;
        }
        let snapshot = normalize(local_data, loops, throw_states);
        let hash = snapshot_hash(&snapshot);
        let key = memo_key(part, stop_parts);
        let bucket = self.graphreach_memo.entry(hash).or_default();
        for (known, entries) in bucket.iter_mut() {
            if *known == snapshot {
                if entries.insert(key, result.to_vec()).is_none() {
                    self.graphreach_memo_refs += result.len();
                }
                return;
            }
        }
        let mut entries: std::collections::HashMap<
            (usize, Vec<usize>),
            Vec<GraphPartRef>,
            crate::graph::fast_hasher::FastBuildHasher,
        > = crate::graph::fast_hasher::fast_hash_map();
        entries.insert(key, result.to_vec());
        bucket.push((snapshot, entries));
        self.graphreach_memo_refs += result.len();
    }
}
