// SPDX-License-Identifier: LGPL-3.0-or-later
//! Loop detection walk of `Graph` (split of `Graph.java`):
//! `getLoops`/`getLoopsWalk`/`findPartsOutsideTry` and the
//! break-candidate hooks.
//!
//! Java `List<Loop>`/`List<ThrowState>` mutation becomes
//! `&mut Vec<LoopRef>` / `&mut [ThrowState]`; candidate lists are
//! snapshotted and written back per phase (RefCell borrows
//! cannot be held across `leadsTo` calls, which reset loop
//! marks). Java `HashMap` iteration order over removed
//! candidates is unspecified — insertion order is used.
//! Java `==` identity checks on parts are `Rc::ptr_eq`;
//! list/set membership is `(start, end)` equality.

use crate::flash::base_local_data::BaseLocalData;
use crate::graph::GraphContext;
use crate::graph::finalize::loop_finalize::{FinalizeLoopInputs, FinalizeLoopOutputs};
use crate::graph::graph_source::GraphSource;
use crate::graph::loop_::LoopRef;
use crate::graph::throw_state::ThrowState;
use std::rc::Rc;

use crate::graph::finalize::loop_finalize::finalize_loop;
use crate::graph::graph_part::GraphPartRef;
use crate::graph::graph_part::contains_part;
use crate::graph::hooks::hooks_dispatch::check_part;
use crate::graph::hooks::loop_hooks::check_get_loops_part;
use crate::graph::hooks::loop_hooks::part_is_switch;
use crate::graph::loops::get_loops_branches::walk_many_branches;
use crate::graph::reachability::reachable_parts::get_common_part;

pub(super) fn opt_ptr_eq(a: Option<&GraphPartRef>, b: &GraphPartRef) -> bool {
    a.is_some_and(|part| Rc::ptr_eq(part, b))
}

use super::get_loops_try::{
    GetLoopsTryInputs, GetLoopsTryOutcome, GetLoopsTryOutputs, get_loops_last_p1,
    get_loops_try_block,
};
use super::loop_walk_inputs::{
    GetLoopsWalkInputs, GetLoopsWalkOutputs, WalkBranchesInputs, WalkBranchesOutputs,
};

pub(crate) fn get_loops_walk(
    graph: &mut GraphContext,
    inputs: &GetLoopsWalkInputs<'_>,
    outputs: &mut GetLoopsWalkOutputs<'_>,
) {
    let code = inputs.code;
    let local_data = inputs.local_data;
    let part_in = inputs.part_in;
    let stop_part = inputs.stop_part;
    let level = inputs.level;
    let loops = &mut *outputs.loops;
    let throw_states = &mut *outputs.throw_states;
    let visited = &mut *outputs.visited;

    let mut part = part_in.clone();
    'loopwalk: loop {
        let Some(checked) = check_part(graph, local_data, None, &part) else {
            return;
        };
        part = checked;
        if !contains_part(visited, &part) {
            visited.push(part.clone());
        }
        check_get_loops_part(graph, &part);

        let (last_p1, can_be_candidate) = get_loops_last_p1(loops, &part, throw_states);

        let GetLoopsTryOutcome {
            is_loop,
            current_loop,
            early_return,
        } = get_loops_try_block(
            &mut *graph,
            &GetLoopsTryInputs {
                code,
                local_data,
                part: &part,
                stop_part,
                last_p1: &last_p1,
                can_be_candidate,
                level,
            },
            &mut GetLoopsTryOutputs {
                loops: &mut *loops,
                throw_states: &mut *throw_states,
            },
        );
        for ts in throw_states.iter_mut() {
            if contains_part(&ts.throwing_parts, &part) {
                ts.state = 1;
            }
        }
        if early_return {
            return;
        }

        walk_throw_targets(
            &mut ThrowTargetWalk {
                graph: &mut *graph,
                code,
                local_data,
                throw_states: &mut *throw_states,
                visited: &mut *visited,
                loops: &mut *loops,
            },
            stop_part,
            level,
            &part,
        );

        if let Some(tail) = walk_branches(
            graph,
            &WalkBranchesInputs {
                code,
                local_data,
                part: &part,
                stop_part,
                level,
                is_loop,
                has_current_loop: current_loop.is_some(),
            },
            &mut WalkBranchesOutputs {
                loops,
                throw_states,
                visited,
            },
        ) {
            // Java also sets its (never-read) `first` flag.
            part = tail;
            continue 'loopwalk;
        }

        if is_loop && let Some(current) = current_loop.clone() {
            finalize_loop(
                graph,
                &FinalizeLoopInputs {
                    code,
                    local_data,
                    current_loop: &current,
                    stop_part,
                    level,
                },
                &mut FinalizeLoopOutputs {
                    loops,
                    throw_states,
                    visited,
                },
            );
        }
        break;
    }
}

/// Throw-target recursion state of [`get_loops_walk`].
struct ThrowTargetWalk<'a> {
    graph: &'a mut GraphContext,
    code: &'a Rc<dyn GraphSource>,
    local_data: &'a dyn BaseLocalData,
    throw_states: &'a mut [ThrowState],
    visited: &'a mut Vec<GraphPartRef>,
    loops: &'a mut Vec<LoopRef>,
}

/// Recurses into throw-target parts not yet visited.
fn walk_throw_targets(
    ctx: &mut ThrowTargetWalk<'_>,
    stop_part: Option<&[GraphPartRef]>,
    level: i32,
    part: &GraphPartRef,
) {
    let throw_targets: Vec<GraphPartRef> = ctx
        .throw_states
        .iter()
        .filter(|ts| contains_part(&ts.throwing_parts, part))
        .filter_map(|ts| ts.target_part.clone())
        .collect();
    for target in throw_targets {
        if !contains_part(&*ctx.visited, &target) {
            get_loops_walk(
                &mut *ctx.graph,
                &GetLoopsWalkInputs {
                    code: ctx.code,
                    local_data: ctx.local_data,
                    part_in: &target,
                    stop_part,
                    level,
                },
                &mut GetLoopsWalkOutputs {
                    loops: &mut *ctx.loops,
                    throw_states: &mut *ctx.throw_states,
                    visited: &mut *ctx.visited,
                },
            );
        }
    }
}

fn walk_branches(
    graph: &mut GraphContext,
    inputs: &WalkBranchesInputs<'_>,
    outputs: &mut WalkBranchesOutputs<'_>,
) -> Option<GraphPartRef> {
    let next_parts = inputs.part.borrow().next_parts.clone();
    if next_parts.len() == 2 && !part_is_switch(graph, inputs.part) {
        walk_two_branches(graph, inputs, outputs, &next_parts);
        return None;
    }
    if next_parts.len() > 2 || part_is_switch(graph, inputs.part) {
        walk_many_branches(graph, inputs, outputs, &next_parts);
        return None;
    }
    if next_parts.len() == 1 {
        if !inputs.is_loop || !inputs.has_current_loop {
            // Java also sets its (never-read) `first` flag.
            return Some(next_parts[0].clone());
        }
        get_loops_walk(
            graph,
            &GetLoopsWalkInputs {
                code: inputs.code,
                local_data: inputs.local_data,
                part_in: &next_parts[0],
                stop_part: inputs.stop_part,
                level: inputs.level,
            },
            &mut GetLoopsWalkOutputs {
                loops: &mut *outputs.loops,
                throw_states: &mut *outputs.throw_states,
                visited: &mut *outputs.visited,
            },
        );
    }
    None
}

/// Two-successor branch of [`walk_branches`].
fn walk_two_branches(
    graph: &mut GraphContext,
    inputs: &WalkBranchesInputs<'_>,
    outputs: &mut WalkBranchesOutputs<'_>,
    next_parts: &[GraphPartRef],
) {
    let code = inputs.code;
    let local_data = inputs.local_data;
    let part = inputs.part;
    let stop_part = inputs.stop_part;
    let level = inputs.level;
    let loops = &mut *outputs.loops;
    let throw_states = &mut *outputs.throw_states;
    let visited = &mut *outputs.visited;

    if true {
        let next = get_common_part(
            graph,
            local_data,
            Some(part),
            next_parts,
            loops.as_slice(),
            &*throw_states,
        );
        let mut stop2 = stop_part.map_or_else(Vec::new, <[GraphPartRef]>::to_vec);
        if let Some(n) = &next {
            stop2.push(n.clone());
        }
        if next.as_ref().is_none_or(|n| !Rc::ptr_eq(n, &next_parts[0])) {
            get_loops_walk(
                graph,
                &GetLoopsWalkInputs {
                    code,
                    local_data,
                    part_in: &next_parts[0],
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
        if next.as_ref().is_none_or(|n| !Rc::ptr_eq(n, &next_parts[1])) {
            get_loops_walk(
                graph,
                &GetLoopsWalkInputs {
                    code,
                    local_data,
                    part_in: &next_parts[1],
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
