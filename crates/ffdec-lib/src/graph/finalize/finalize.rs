// SPDX-License-Identifier: LGPL-3.0-or-later
//! Loop finalization of `Graph` (split of `Graph.java` at the
//! break-candidate finalization seam): candidate cleanup,
//! throw-state replacement, stop-part filtering, candidate
//! merging, winner selection, phase propagation, and re-walks.
//! See `get_loops.rs` for the module-level porting notes.

use crate::graph::loops::loop_walk_inputs::{GetLoopsWalkInputs, GetLoopsWalkOutputs};
use std::rc::Rc;

use crate::flash::base_local_data::BaseLocalData;
use crate::graph::GraphContext;
use crate::graph::graph_part::{GraphPartRef, contains_part};
use crate::graph::graph_source::GraphSource;
use crate::graph::hooks::hooks::clear_loops;
use crate::graph::hooks::hooks::clear_throw_states;
use crate::graph::loop_::LoopRef;
use crate::graph::loops::get_loops::get_loops_walk;
use crate::graph::throw_state::ThrowState;

pub(super) fn removed_upsert(
    removed: &mut Vec<(GraphPartRef, i32)>,
    key: &GraphPartRef,
    level: i32,
) {
    use crate::graph::graph_part::part_eq;
    if let Some(entry) = removed.iter_mut().find(|(known, _)| part_eq(known, key)) {
        entry.1 = level;
    } else {
        removed.push((key.clone(), level));
    }
}

pub fn get_loops(
    graph: &mut GraphContext,
    local_data: &dyn BaseLocalData,
    first_part: &GraphPartRef,
    loops: &mut Vec<LoopRef>,
    throw_states: &mut [ThrowState],
    stop_part: Option<&[GraphPartRef]>,
) {
    clear_loops(loops);
    clear_throw_states(throw_states);
    let Some(code) = graph.code.clone() else {
        clear_loops(loops);
        clear_throw_states(throw_states);
        return;
    };
    get_loops_walk(
        graph,
        &GetLoopsWalkInputs {
            code: &code,
            local_data,
            part_in: first_part,
            stop_part,
            level: 0,
        },
        &mut GetLoopsWalkOutputs {
            loops,
            throw_states,
            visited: &mut Vec::new(),
        },
    );
    clear_loops(loops);
    clear_throw_states(throw_states);
}

pub(crate) fn find_parts_outside_try(
    ts: &ThrowState,
    part: &GraphPartRef,
    ret: &mut Vec<GraphPartRef>,
    visited: &mut Vec<GraphPartRef>,
) {
    if contains_part(visited, part) {
        return;
    }
    visited.push(part.clone());
    if !contains_part(&ts.throwing_parts, part) {
        ret.push(part.clone());
        return;
    }
    for next in part.borrow().next_parts.clone() {
        find_parts_outside_try(ts, &next, ret, visited);
    }
}

/// Read-only inputs of [`finalize_loop`].
pub(crate) struct FinalizeLoopInputs<'a> {
    pub code: &'a Rc<dyn GraphSource>,
    pub local_data: &'a dyn BaseLocalData,
    pub current_loop: &'a LoopRef,
    pub stop_part: Option<&'a [GraphPartRef]>,
    pub level: i32,
}

/// Mutable outputs of [`finalize_loop`].
pub(crate) struct FinalizeLoopOutputs<'a> {
    pub loops: &'a mut Vec<LoopRef>,
    pub throw_states: &'a mut [ThrowState],
    pub visited: &'a mut Vec<GraphPartRef>,
}

pub(crate) fn finalize_loop(
    graph: &mut GraphContext,
    inputs: &FinalizeLoopInputs<'_>,
    outputs: &mut FinalizeLoopOutputs<'_>,
) {
    let code = inputs.code;
    let local_data = inputs.local_data;
    let current_loop = inputs.current_loop;
    let stop_part = inputs.stop_part;
    let level = inputs.level;
    let loops = &mut *outputs.loops;
    let throw_states = &mut *outputs.throw_states;
    let visited = &mut *outputs.visited;
    let mut st = crate::graph::finalize::finalize_phases::phase_collect_candidates(
        graph,
        local_data,
        current_loop,
        throw_states,
    );
    crate::graph::finalize::finalize_phases::phase_stop_winners(
        graph,
        code,
        local_data,
        throw_states,
        current_loop,
        &mut st,
    );
    crate::graph::finalize::finalize_phases::phase_merge_candidates(
        graph,
        code,
        local_data,
        throw_states,
        loops,
        &mut st,
    );
    crate::graph::finalize::finalize_phases::phase_pick_winner(current_loop, loops, &mut st);
    let loops_snapshot = loops.clone();
    let mut start = false;
    for el in &loops_snapshot {
        if start {
            el.borrow_mut().phase = 1;
        }
        if Rc::ptr_eq(el, current_loop) {
            start = true;
        }
    }
    let mut removed_visited: Vec<GraphPartRef> = Vec::new();
    for (removed_part, removed_level) in st.removed.clone() {
        if contains_part(&removed_visited, &removed_part) {
            continue;
        }
        get_loops_walk(
            graph,
            &GetLoopsWalkInputs {
                code,
                local_data,
                part_in: &removed_part,
                stop_part,
                level: removed_level,
            },
            &mut GetLoopsWalkOutputs {
                loops,
                throw_states,
                visited,
            },
        );
        removed_visited.push(removed_part);
    }
    let mut start = false;
    for el in &loops_snapshot {
        if Rc::ptr_eq(el, current_loop) {
            start = true;
        }
        if start {
            el.borrow_mut().phase = 2;
        }
    }
    // Bound in a statement first: an `if let` scrutinee
    // temporary would keep the loop RefCell borrowed through
    // the re-walk below, breaking its `leadsTo` mark reset.
    let loop_break = current_loop.borrow().loop_break.clone();
    if let Some(loop_break) = loop_break {
        get_loops_walk(
            graph,
            &GetLoopsWalkInputs {
                code,
                local_data,
                part_in: &loop_break,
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
