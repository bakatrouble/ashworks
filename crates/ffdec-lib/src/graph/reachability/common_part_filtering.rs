// SPDX-License-Identifier: LGPL-3.0-or-later
//! Most-common-part helpers (split for the layout
//! limit).

use std::rc::Rc;

use crate::flash::base_local_data::BaseLocalData;
use crate::graph::GraphContext;
use crate::graph::fast_hasher::{FastBuildHasher, fast_hash_map};
use crate::graph::graph_part::part_key;
use crate::graph::graph_part::reachability::{LeadsToInputs, leads_to};
use crate::graph::graph_part::{GraphPartRef, contains_part, part_eq};
use crate::graph::graph_source::GraphSource;
use crate::graph::loop_::LoopRef;
use crate::graph::reachability::reachability_cache::GraphPartBitSet;
use crate::graph::throw_state::ThrowState;

use super::common_part::{PartCommon, bump};
use crate::graph::reachability::closure_plumbing::closure_reachable_bits;
use crate::graph::reachability::reachability_plumbing::get_reachability_part_index;
use crate::graph::reachability::reachable_parts::get_reachable_parts;
use crate::graph::reachability::reachable_walk::get_reachable_parts_stop;

/// Deduped parts + phase-1 loop continues of
/// [`get_most_common_part_inner`].
pub(super) fn common_dedup_parts(
    parts_in: &[GraphPartRef],
    loops: &[LoopRef],
) -> (Vec<GraphPartRef>, Vec<GraphPartRef>) {
    // Unique copy (Java HashSet dedup; first occurrence kept).
    let mut parts: Vec<GraphPartRef> = Vec::new();
    for part in parts_in {
        if !contains_part(&parts, part) {
            parts.push(part.clone());
        }
    }

    let mut loop_continues: Vec<GraphPartRef> = Vec::new();
    for loop_ref in loops {
        let borrowed = loop_ref.borrow();
        if borrowed.phase == 1 {
            if let Some(part) = &borrowed.loop_continue {
                loop_continues.push(part.clone());
            }
            if let Some(part) = &borrowed.loop_pre_continue {
                loop_continues.push(part.clone());
            }
        }
    }
    (parts, loop_continues)
}

/// Reach-count bundle of [`get_most_common_part_inner`].
pub(super) struct CommonCounts {
    pub(super) reach_counts: Vec<PartCommon>,
    pub(super) independent_counts: Vec<(GraphPartRef, i32)>,
    pub(super) independent_index: std::collections::HashMap<(i32, i32), usize, FastBuildHasher>,
}

/// Reach-count phase of [`get_most_common_part_inner`].
pub(super) fn common_reach_counts(
    graph: &mut GraphContext,
    local_data: &dyn BaseLocalData,
    parts: &[GraphPartRef],
    case_entries: &[GraphPartRef],
    loops: &[LoopRef],
    throw_states: &[ThrowState],
) -> CommonCounts {
    // Only reach counts are retained (Java comment: full sets
    // cost quadratic memory for switches sharing a tail).
    // Java `LinkedHashMap<GraphPart, ...>` keyed by (start,end)
    // equality: vec keeps insertion order, index map makes
    // bumps O(1) instead of linear scans.
    let mut reach_counts: Vec<PartCommon> = Vec::new();
    let mut reach_index: std::collections::HashMap<(i32, i32), usize, FastBuildHasher> =
        fast_hash_map();
    let mut independent_counts: Vec<(GraphPartRef, i32)> = Vec::new();
    let mut independent_index: std::collections::HashMap<(i32, i32), usize, FastBuildHasher> =
        fast_hash_map();
    for p in parts {
        let mut r1: Vec<GraphPartRef> = Vec::new();
        get_reachable_parts(graph, local_data, p, &mut r1, loops, throw_states);
        if !case_entries.is_empty() {
            let mut independent: Vec<GraphPartRef> = Vec::new();
            get_reachable_parts_stop(
                graph,
                local_data,
                p,
                &mut independent,
                loops,
                throw_states,
                case_entries,
            );
            if !contains_part(&independent, p) {
                independent.push(p.clone());
            }
            for reached in &independent {
                let key = part_key(reached);
                if let Some(&at) = independent_index.get(&key) {
                    independent_counts[at].1 += 1;
                } else {
                    independent_index.insert(key, independent_counts.len());
                    independent_counts.push((reached.clone(), 1));
                }
            }
        }
        bump(&mut reach_counts, &mut reach_index, p);
        for reached in &r1 {
            if !part_eq(reached, p) {
                bump(&mut reach_counts, &mut reach_index, reached);
            }
        }
    }
    CommonCounts {
        reach_counts,
        independent_counts,
        independent_index,
    }
}

/// Read-only inputs of [`common_filter_candidates`].
pub(super) struct CommonFilterInputs<'a> {
    pub(super) local_data: &'a dyn BaseLocalData,
    pub(super) code: &'a Rc<dyn GraphSource>,
    pub(super) parts: &'a [GraphPartRef],
    pub(super) loop_continues: &'a [GraphPartRef],
    pub(super) reach_counts: &'a [PartCommon],
    pub(super) independent_counts: &'a [(GraphPartRef, i32)],
    pub(super) independent_index: &'a std::collections::HashMap<(i32, i32), usize, FastBuildHasher>,
    pub(super) case_entries: &'a [GraphPartRef],
}

/// Candidate-filter phase of [`get_most_common_part_inner`];
/// `Err` carries an early-return common part.
pub(super) fn common_filter_candidates(
    graph: &mut GraphContext,
    loops: &[LoopRef],
    throw_states: &[ThrowState],
    inputs: &CommonFilterInputs<'_>,
) -> Result<Vec<PartCommon>, GraphPartRef> {
    let local_data = inputs.local_data;
    let code = inputs.code;
    let parts = inputs.parts;
    let loop_continues = inputs.loop_continues;
    let reach_counts = inputs.reach_counts;
    let independent_counts = inputs.independent_counts;
    let independent_index = inputs.independent_index;
    let case_entries = inputs.case_entries;
    let mut common_set: Vec<PartCommon> = Vec::new();
    for candidate in reach_counts {
        let r = &candidate.part;
        if contains_part(loop_continues, r) {
            continue;
        }
        if !case_entries.is_empty()
            && !contains_part(case_entries, r)
            && independent_index
                .get(&part_key(r))
                .and_then(|&at| independent_counts.get(at))
                .map_or(0, |(_, count)| *count)
                < 2
        {
            continue;
        }
        let common_level = candidate.level;
        let mut common = common_level == i32::try_from(parts.len()).unwrap_or(i32::MAX);
        if common {
            let mut to_process: Vec<GraphPartRef> = parts.to_vec();
            let mut visited: Vec<GraphPartRef> = Vec::new();
            'loopprocess: while let Some(p) = to_process.pop() {
                if Rc::ptr_eq(&p, r) {
                    continue;
                }
                if contains_part(loop_continues, &p) {
                    continue;
                }
                if contains_part(&visited, &p) {
                    continue;
                }
                visited.push(p.clone());
                let nexts = p.borrow().next_parts.clone();
                for n in &nexts {
                    if Rc::ptr_eq(n, r) {
                        continue;
                    }
                    if contains_part(loop_continues, n) {
                        continue;
                    }
                    if contains_part(&visited, n) {
                        continue;
                    }
                    if !leads_to(LeadsToInputs {
                        local_data,
                        gr: graph,
                        code: code.as_ref(),
                        from: n,
                        part: r,
                        loops,
                        throw_states,
                        first_can_be_loop_continue: false,
                    }) {
                        common = false;
                        break 'loopprocess;
                    }
                }
                to_process.extend(nexts);
            }
            if common {
                return Err(r.clone());
            }
        }
        common_set.push(candidate.clone());
    }
    Ok(common_set)
}

/// Per-candidate reachable bit sets of
/// [`common_select_first`].
pub(super) fn common_bits_map(
    graph: &mut GraphContext,
    local_data: &dyn BaseLocalData,
    common_set: &[PartCommon],
    loops: &[LoopRef],
    throw_states: &[ThrowState],
) -> CommonBits {
    let mut bits_map: std::collections::HashMap<usize, Option<GraphPartBitSet>, FastBuildHasher> =
        fast_hash_map();
    let mut index_map: std::collections::HashMap<usize, usize, FastBuildHasher> = fast_hash_map();
    for candidate in common_set {
        let ptr = Rc::as_ptr(&candidate.part).cast::<u8>() as usize;
        bits_map.entry(ptr).or_insert_with(|| {
            closure_reachable_bits(
                graph,
                local_data,
                &candidate.part,
                loops,
                throw_states,
                false,
            )
        });
        index_map
            .entry(ptr)
            .or_insert_with(|| get_reachability_part_index(graph, &candidate.part));
    }
    CommonBits {
        bits_map,
        index_map,
    }
}

/// Bit-set/index maps of [`common_select_first`].
pub(super) struct CommonBits {
    pub(super) bits_map: std::collections::HashMap<usize, Option<GraphPartBitSet>, FastBuildHasher>,
    pub(super) index_map: std::collections::HashMap<usize, usize, FastBuildHasher>,
}

/// TreeSet-emulation selection of
/// [`get_most_common_part_inner`].
pub(super) fn common_select_first(
    graph: &mut GraphContext,
    local_data: &dyn BaseLocalData,
    code: &Rc<dyn GraphSource>,
    common_set: Vec<PartCommon>,
    parts: &[GraphPartRef],
    loops: &[LoopRef],
    throw_states: &[ThrowState],
) -> Option<PartCommon> {
    // Java TreeSet with the leadsTo comparator: level
    // descending, ties ordered by leadsTo reachability
    // (Graph.java:864-885). That comparator is not a total
    // order (mutually reachable same-level parts compare
    // Less both ways), which Rust's sort_by rejects with a
    // panic; emulate TreeSet.add instead: binary-search
    // the kept candidates and skip comparator-equal
    // duplicates, which also cannot panic on inconsistency.
    //
    // Per-candidate reachable bit sets are fetched once
    // up front (exact for this context); comparator and
    // dedup questions then answer by bit test instead
    // of one context prepare per pair.
    let CommonBits {
        bits_map,
        index_map,
    } = common_bits_map(graph, local_data, &common_set, loops, throw_states);
    let leads_bits = |gr: &mut GraphContext, from: &GraphPartRef, to: &GraphPartRef| -> bool {
        let from_ptr = Rc::as_ptr(from).cast::<u8>() as usize;
        let to_ptr = Rc::as_ptr(to).cast::<u8>() as usize;
        if let (Some(Some(bits)), Some(&idx)) = (bits_map.get(&from_ptr), index_map.get(&to_ptr)) {
            return bits.get(idx);
        }
        leads_to(LeadsToInputs {
            local_data,
            gr,
            code: code.as_ref(),
            from,
            part: to,
            loops,
            throw_states,
            first_can_be_loop_continue: false,
        })
    };
    let gr: &mut GraphContext = graph;
    let mut compare = |a: &PartCommon, b: &PartCommon| {
        let level_compare = b.level.cmp(&a.level);
        if level_compare != std::cmp::Ordering::Equal {
            return level_compare;
        }
        if leads_bits(gr, &a.part, &b.part) {
            return std::cmp::Ordering::Less;
        }
        if leads_bits(gr, &b.part, &a.part) {
            return std::cmp::Ordering::Greater;
        }
        std::cmp::Ordering::Equal
    };
    let mut sorted: Vec<PartCommon> = Vec::new();
    for candidate in common_set {
        match sorted.binary_search_by(|kept| compare(kept, &candidate)) {
            Ok(_) => {}
            Err(pos) => sorted.insert(pos, candidate),
        }
    }
    let common_set = sorted;
    // TreeSet dedup: drop candidates comparing equal to an
    // already-kept one under the same comparator.
    let mut deduped: Vec<PartCommon> = Vec::new();
    for candidate in common_set {
        let duplicate = deduped.iter().any(|kept| {
            kept.level == candidate.level
                && !leads_bits(gr, &kept.part, &candidate.part)
                && !leads_bits(gr, &candidate.part, &kept.part)
        });
        if !duplicate {
            deduped.push(candidate);
        }
    }
    let common_set = deduped;

    let mut first_common: Option<PartCommon> = None;
    for pc in &common_set {
        if pc.level <= 1 {
            break;
        }
        match &first_common {
            None => first_common = Some(pc.clone()),
            Some(current) => {
                if pc.level < current.level {
                    break;
                } else if leads_bits(gr, &pc.part, &current.part)
                    && !leads_bits(gr, &current.part, &pc.part)
                {
                    // Prefer the start of a shared tail over
                    // its later blocks.
                    first_common = Some(pc.clone());
                } else if contains_part(parts, &current.part)
                    && !contains_part(parts, &pc.part)
                    && !leads_bits(gr, &current.part, &pc.part)
                {
                    // Prefer the shared tail over a case entry.
                    first_common = Some(pc.clone());
                }
            }
        }
    }
    first_common
}
