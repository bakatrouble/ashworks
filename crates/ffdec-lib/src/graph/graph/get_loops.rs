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
use crate::graph::graph::GraphContext;
use crate::graph::graph::finalize::{FinalizeLoopInputs, FinalizeLoopOutputs};
use crate::graph::graph_source::GraphSource;
use crate::graph::loop_::LoopRef;
use crate::graph::throw_state::ThrowState;
use std::rc::Rc;

use super::finalize::finalize_loop;
use super::get_loops_branches::walk_many_branches;
use super::hooks::check_get_loops_part;
use super::hooks::part_is_switch;
use super::hooks_dispatch::check_part;
use super::reachability::get_common_part;
use crate::graph::graph_part::GraphPartRef;
use crate::graph::graph_part::contains_part;

pub(super) fn opt_ptr_eq(a: Option<&GraphPartRef>, b: &GraphPartRef) -> bool {
    a.is_some_and(|part| Rc::ptr_eq(part, b))
}

use super::get_loops_args::{GetLoopsWalkArgs, WalkBranchesArgs};
use super::get_loops_try::{
    GetLoopsTryInputs, GetLoopsTryOutcome, GetLoopsTryOutputs, get_loops_last_p1,
    get_loops_try_block,
};

pub(crate) fn get_loops_walk(args: GetLoopsWalkArgs) {
    let GetLoopsWalkArgs {
        graph,
        code,
        local_data,
        part_in,
        loops,
        throw_states,
        stop_part,
        first: _first,
        visited,
        level,
    } = args;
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

        walk_throw_targets(&mut ThrowTargetWalk {
            graph: &mut *graph,
            code,
            local_data,
            throw_states: &mut *throw_states,
            stop_part,
            visited: &mut *visited,
            level,
            part: &part,
            loops: &mut *loops,
        });

        if let Some(tail) = walk_branches(WalkBranchesArgs {
            graph,
            code,
            local_data,
            part: &part,
            loops,
            throw_states,
            stop_part,
            visited,
            level,
            is_loop,
            has_current_loop: current_loop.is_some(),
        }) {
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

/// Throw-target recursion parameters of
/// [`get_loops_walk`].
struct ThrowTargetWalk<'a> {
    graph: &'a mut GraphContext,
    code: &'a Rc<dyn GraphSource>,
    local_data: &'a dyn BaseLocalData,
    throw_states: &'a mut [ThrowState],
    stop_part: Option<&'a [GraphPartRef]>,
    visited: &'a mut Vec<GraphPartRef>,
    level: i32,
    part: &'a GraphPartRef,
    loops: &'a mut Vec<LoopRef>,
}

/// Recurses into throw-target parts not yet visited.
fn walk_throw_targets(ctx: &mut ThrowTargetWalk<'_>) {
    let throw_targets: Vec<GraphPartRef> = ctx
        .throw_states
        .iter()
        .filter(|ts| contains_part(&ts.throwing_parts, ctx.part))
        .filter_map(|ts| ts.target_part.clone())
        .collect();
    for target in throw_targets {
        if !contains_part(&*ctx.visited, &target) {
            get_loops_walk(GetLoopsWalkArgs {
                graph: &mut *ctx.graph,
                code: ctx.code,
                local_data: ctx.local_data,
                part_in: &target,
                loops: &mut *ctx.loops,
                throw_states: &mut *ctx.throw_states,
                stop_part: ctx.stop_part,
                first: false,
                visited: &mut *ctx.visited,
                level: ctx.level,
            });
        }
    }
}

fn walk_branches(args: WalkBranchesArgs) -> Option<GraphPartRef> {
    let next_parts = args.part.borrow().next_parts.clone();
    if next_parts.len() == 2 && !part_is_switch(args.graph, args.part) {
        walk_two_branches(args, &next_parts);
        return None;
    }
    if next_parts.len() > 2 || part_is_switch(args.graph, args.part) {
        walk_many_branches(args, &next_parts);
        return None;
    }
    if next_parts.len() == 1 {
        if !args.is_loop || !args.has_current_loop {
            // Java also sets its (never-read) `first` flag.
            return Some(next_parts[0].clone());
        }
        get_loops_walk(GetLoopsWalkArgs {
            graph: args.graph,
            code: args.code,
            local_data: args.local_data,
            part_in: &next_parts[0],
            loops: args.loops,
            throw_states: args.throw_states,
            stop_part: args.stop_part,
            first: false,
            visited: args.visited,
            level: args.level,
        });
    }
    None
}

/// Two-successor branch of [`walk_branches`].
fn walk_two_branches(args: WalkBranchesArgs, next_parts: &[GraphPartRef]) {
    let WalkBranchesArgs {
        graph,
        code,
        local_data,
        part,
        loops,
        throw_states,
        stop_part,
        visited,
        level,
        is_loop: _,
        has_current_loop: _,
    } = args;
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
            get_loops_walk(GetLoopsWalkArgs {
                graph,
                code,
                local_data,
                part_in: &next_parts[0],
                loops,
                throw_states,
                stop_part: Some(&stop2),
                first: false,
                visited,
                level: level + 1,
            });
        }
        if next.as_ref().is_none_or(|n| !Rc::ptr_eq(n, &next_parts[1])) {
            get_loops_walk(GetLoopsWalkArgs {
                graph,
                code,
                local_data,
                part_in: &next_parts[1],
                loops,
                throw_states,
                stop_part: Some(&stop2),
                first: false,
                visited,
                level: level + 1,
            });
        }
        if let Some(n) = next {
            get_loops_walk(GetLoopsWalkArgs {
                graph,
                code,
                local_data,
                part_in: &n,
                loops,
                throw_states,
                stop_part,
                first: false,
                visited,
                level,
            });
        }
    }
}
