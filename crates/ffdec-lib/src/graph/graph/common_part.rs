// SPDX-License-Identifier: LGPL-3.0-or-later
//! Most-common-part search of `Graph` (split of `Graph.java`):
//! `getMostCommonPart` and the `PartCommon` candidate type.
//! See `reachability.rs` for the module-level porting notes.

use crate::flash::base_local_data::BaseLocalData;
use crate::graph::fast_hasher::FastBuildHasher;
use crate::graph::graph::GraphContext;
use crate::graph::graph_part::GraphPartRef;
use crate::graph::graph_part::part_key;

use super::common_part_helpers::{
    CommonCounts, CommonFilterInputs, common_dedup_parts, common_filter_candidates,
    common_reach_counts, common_select_first,
};
use crate::graph::loop_::LoopRef;
use crate::graph::throw_state::ThrowState;

pub fn get_most_common_part(
    graph: &mut GraphContext,
    local_data: &dyn BaseLocalData,
    parts: &[GraphPartRef],
    loops: &[LoopRef],
    throw_states: &[ThrowState],
    _stop_part: &[GraphPartRef],
) -> Option<GraphPartRef> {
    get_most_common_part_inner(graph, local_data, parts, loops, throw_states, &[])
}

pub(crate) fn get_most_common_part_inner(
    graph: &mut GraphContext,
    local_data: &dyn BaseLocalData,
    parts_in: &[GraphPartRef],
    loops: &[LoopRef],
    throw_states: &[ThrowState],
    case_entries: &[GraphPartRef],
) -> Option<GraphPartRef> {
    if parts_in.is_empty() {
        return None;
    }
    let code = graph.code.clone()?;
    let (parts, loop_continues) = common_dedup_parts(parts_in, loops);

    let CommonCounts {
        reach_counts,
        independent_counts,
        independent_index,
    } = common_reach_counts(graph, local_data, &parts, case_entries, loops, throw_states);

    let common_set = match common_filter_candidates(
        &mut *graph,
        loops,
        throw_states,
        &CommonFilterInputs {
            local_data,
            code: &code,
            parts: &parts,
            loop_continues: &loop_continues,
            reach_counts: &reach_counts,
            independent_counts: &independent_counts,
            independent_index: &independent_index,
            case_entries,
        },
    ) {
        Ok(set) => set,
        Err(part) => return Some(part),
    };

    common_select_first(
        graph,
        local_data,
        &code,
        common_set,
        &parts,
        loops,
        throw_states,
    )
    .map(|pc| pc.part)
}

pub(super) fn bump(
    counts: &mut Vec<PartCommon>,
    index: &mut std::collections::HashMap<(i32, i32), usize, FastBuildHasher>,
    part: &GraphPartRef,
) {
    let key = part_key(part);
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
