// SPDX-License-Identifier: LGPL-3.0-or-later
//! Many-successor branch of
//! `get_loops::walk_branches` (split for the layout
//! limit).

use std::rc::Rc;

use crate::graph::graph_part::GraphPartRef;
use crate::graph::graph_part::contains_part;

use crate::graph::GraphContext;
use crate::graph::loops::get_loops::get_loops_walk;
use crate::graph::reachability::common_part::get_most_common_part;

use super::loop_walk_inputs::{
    GetLoopsWalkInputs, GetLoopsWalkOutputs, WalkBranchesInputs, WalkBranchesOutputs,
};

/// Many-successor branch of
/// `get_loops::walk_branches`.
pub(super) fn walk_many_branches(
    graph: &mut GraphContext,
    inputs: &WalkBranchesInputs<'_>,
    outputs: &mut WalkBranchesOutputs<'_>,
    next_parts: &[GraphPartRef],
) {
    let code = inputs.code;
    let local_data = inputs.local_data;
    let stop_part = inputs.stop_part;
    let level = inputs.level;
    let loops = &mut *outputs.loops;
    let throw_states = &mut *outputs.throw_states;
    let visited = &mut *outputs.visited;
    if true {
        let next = get_most_common_part(
            graph,
            local_data,
            next_parts,
            loops.as_slice(),
            &*throw_states,
            stop_part.unwrap_or(&[]),
        );
        for p in next_parts {
            let mut stop2 = stop_part.map_or_else(Vec::new, <[GraphPartRef]>::to_vec);
            if let Some(n) = &next {
                stop2.push(n.clone());
            }
            for p2 in next_parts {
                if !Rc::ptr_eq(p2, p) && !contains_part(&stop2, p2) {
                    stop2.push(p2.clone());
                }
            }
            if next.as_ref().is_none_or(|n| !Rc::ptr_eq(n, p)) {
                get_loops_walk(
                    graph,
                    &GetLoopsWalkInputs {
                        code,
                        local_data,
                        part_in: p,
                        stop_part: Some(&stop2),
                        level: level + 1,
                    },
                    &mut GetLoopsWalkOutputs {
                        loops,
                        throw_states,
                        visited,
                    },
                );
            }
        }
        if let Some(n) = next {
            get_loops_walk(
                graph,
                &GetLoopsWalkInputs {
                    code,
                    local_data,
                    part_in: &n,
                    stop_part,
                    level,
                },
                &mut GetLoopsWalkOutputs {
                    loops,
                    throw_states,
                    visited,
                },
            );
        }
    }
}
