// SPDX-License-Identifier: LGPL-3.0-or-later
//! Most-common-part search of `Graph` (split of `Graph.java`):
//! `getMostCommonPart` and the `PartCommon` candidate type.
//! See `reachability.rs` for the module-level porting notes.

use std::rc::Rc;

use crate::flash::base_local_data::BaseLocalData;
use crate::graph::graph::Graph;
use crate::graph::graph_part::reachability::leads_to;
use crate::graph::graph_part::{GraphPartRef, contains_part, part_eq};
use crate::graph::loop_::LoopRef;
use crate::graph::throw_state::ThrowState;

impl Graph {
    /// Most common successor of `parts` (Java public
    /// `getMostCommonPart`; switch detection).
    #[allow(
        clippy::too_many_arguments,
        reason = "mirrors the 6-argument Java getMostCommonPart"
    )]
    pub fn get_most_common_part(
        &mut self,
        local_data: &dyn BaseLocalData,
        parts: &[GraphPartRef],
        loops: &[LoopRef],
        throw_states: &[ThrowState],
        _stop_part: &[GraphPartRef],
    ) -> Option<GraphPartRef> {
        self.get_most_common_part_inner(local_data, parts, loops, throw_states, &[])
    }

    #[allow(
        clippy::cognitive_complexity,
        clippy::too_many_lines,
        reason = "Java getMostCommonPart kept whole (reach counting + TreeSet selection phases)"
    )]
    pub(crate) fn get_most_common_part_inner(
        &mut self,
        local_data: &dyn BaseLocalData,
        parts_in: &[GraphPartRef],
        loops: &[LoopRef],
        throw_states: &[ThrowState],
        case_entries: &[GraphPartRef],
    ) -> Option<GraphPartRef> {
        if parts_in.is_empty() {
            return None;
        }
        let code = self.code.clone()?;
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

        // Only reach counts are retained (Java comment: full sets
        // cost quadratic memory for switches sharing a tail).
        // Java `LinkedHashMap<GraphPart, ...>` keyed by (start,end)
        // equality: vec keeps insertion order, index map makes
        // bumps O(1) instead of linear scans (FLEX-252).
        let mut reach_counts: Vec<PartCommon> = Vec::new();
        let mut reach_index: std::collections::HashMap<
            (i32, i32),
            usize,
            crate::graph::fast_hasher::FastBuildHasher,
        > = crate::graph::fast_hasher::fast_hash_map();
        let mut independent_counts: Vec<(GraphPartRef, i32)> = Vec::new();
        let mut independent_index: std::collections::HashMap<
            (i32, i32),
            usize,
            crate::graph::fast_hasher::FastBuildHasher,
        > = crate::graph::fast_hasher::fast_hash_map();
        for p in &parts {
            let mut r1: Vec<GraphPartRef> = Vec::new();
            self.get_reachable_parts(local_data, p, &mut r1, loops, throw_states);
            if !case_entries.is_empty() {
                let mut independent: Vec<GraphPartRef> = Vec::new();
                self.get_reachable_parts_stop(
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
                    let key = crate::graph::graph_part::part_key(reached);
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

        let mut first_common: Option<PartCommon> = None;
        let mut common_set: Vec<PartCommon> = Vec::new();
        for candidate in &reach_counts {
            let r = &candidate.part;
            if contains_part(&loop_continues, r) {
                continue;
            }
            if !case_entries.is_empty()
                && !contains_part(case_entries, r)
                && independent_index
                    .get(&crate::graph::graph_part::part_key(r))
                    .and_then(|&at| independent_counts.get(at))
                    .map_or(0, |(_, count)| *count)
                    < 2
            {
                continue;
            }
            let common_level = candidate.level;
            let mut common = common_level == i32::try_from(parts.len()).unwrap_or(i32::MAX);
            if common {
                let mut to_process: Vec<GraphPartRef> = parts.clone();
                let mut visited: Vec<GraphPartRef> = Vec::new();
                'loopprocess: while let Some(p) = to_process.pop() {
                    if Rc::ptr_eq(&p, r) {
                        continue;
                    }
                    if contains_part(&loop_continues, &p) {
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
                        if contains_part(&loop_continues, n) {
                            continue;
                        }
                        if contains_part(&visited, n) {
                            continue;
                        }
                        if !leads_to(
                            local_data,
                            self,
                            code.as_ref(),
                            n,
                            r,
                            loops,
                            throw_states,
                            false,
                        ) {
                            common = false;
                            break 'loopprocess;
                        }
                    }
                    to_process.extend(nexts);
                }
                if common {
                    return Some(r.clone());
                }
            }
            common_set.push(candidate.clone());
        }

        // Java TreeSet with the leadsTo comparator: level
        // descending, ties ordered by leadsTo reachability
        // (Graph.java:864-885). That comparator is not a total
        // order (mutually reachable same-level parts compare
        // Less both ways), which Rust's sort_by rejects with a
        // panic; emulate TreeSet.add instead: binary-search
        // the kept candidates and skip comparator-equal
        // duplicates, which also cannot panic on inconsistency.
        let gr: &mut Graph = self;
        let mut compare = |a: &PartCommon, b: &PartCommon| {
            let level_compare = b.level.cmp(&a.level);
            if level_compare != std::cmp::Ordering::Equal {
                return level_compare;
            }
            if leads_to(
                local_data,
                gr,
                code.as_ref(),
                &a.part,
                &b.part,
                loops,
                throw_states,
                false,
            ) {
                return std::cmp::Ordering::Less;
            }
            if leads_to(
                local_data,
                gr,
                code.as_ref(),
                &b.part,
                &a.part,
                loops,
                throw_states,
                false,
            ) {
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
                    && !leads_to(
                        local_data,
                        gr,
                        code.as_ref(),
                        &kept.part,
                        &candidate.part,
                        loops,
                        throw_states,
                        false,
                    )
                    && !leads_to(
                        local_data,
                        gr,
                        code.as_ref(),
                        &candidate.part,
                        &kept.part,
                        loops,
                        throw_states,
                        false,
                    )
            });
            if !duplicate {
                deduped.push(candidate);
            }
        }
        let common_set = deduped;

        for pc in &common_set {
            if pc.level <= 1 {
                break;
            }
            match &first_common {
                None => first_common = Some(pc.clone()),
                Some(current) => {
                    if pc.level < current.level {
                        break;
                    } else if leads_to(
                        local_data,
                        gr,
                        code.as_ref(),
                        &pc.part,
                        &current.part,
                        loops,
                        throw_states,
                        false,
                    ) && !leads_to(
                        local_data,
                        gr,
                        code.as_ref(),
                        &current.part,
                        &pc.part,
                        loops,
                        throw_states,
                        false,
                    ) {
                        // Prefer the start of a shared tail over
                        // its later blocks.
                        first_common = Some(pc.clone());
                    } else if contains_part(&parts, &current.part)
                        && !contains_part(&parts, &pc.part)
                        && !leads_to(
                            local_data,
                            gr,
                            code.as_ref(),
                            &current.part,
                            &pc.part,
                            loops,
                            throw_states,
                            false,
                        )
                    {
                        // Prefer the shared tail over a case entry.
                        first_common = Some(pc.clone());
                    }
                }
            }
        }
        first_common.map(|pc| pc.part)
    }
}

fn bump(
    counts: &mut Vec<PartCommon>,
    index: &mut std::collections::HashMap<
        (i32, i32),
        usize,
        crate::graph::fast_hasher::FastBuildHasher,
    >,
    part: &GraphPartRef,
) {
    let key = crate::graph::graph_part::part_key(part);
    if let Some(&at) = index.get(&key) {
        counts[at].level += 1;
    } else {
        index.insert(key, counts.len());
        counts.push(PartCommon {
            part: part.clone(),
            level: 1,
        });
    }
}

/// Candidate common part with reach level (Java inner class
/// `PartCommon`).
#[derive(Debug, Clone)]
pub struct PartCommon {
    /// Part (Java `part`).
    pub part: GraphPartRef,
    /// How many sources reach the part (Java `level`).
    pub level: i32,
}

impl PartCommon {
    /// Java `compareTo`: level descending, then closed time,
    /// then start IP.
    #[must_use]
    pub fn compare_to(&self, other: &Self) -> std::cmp::Ordering {
        let ret = other.level.cmp(&self.level);
        if ret != std::cmp::Ordering::Equal {
            return ret;
        }
        let (self_closed, other_closed, self_start, other_start) = (
            self.part.borrow().closed_time,
            other.part.borrow().closed_time,
            self.part.borrow().start,
            other.part.borrow().start,
        );
        let ret = self_closed.cmp(&other_closed);
        if ret == std::cmp::Ordering::Equal {
            return self_start.cmp(&other_start);
        }
        ret
    }
}

impl std::fmt::Display for PartCommon {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "{} (level={})",
            self.part.borrow().to_string_java(),
            self.level
        )
    }
}
