// SPDX-License-Identifier: LGPL-3.0-or-later
//! Last-phase-1/try-block helpers of `get_loops_walk`
//! (split for the layout limit).

use std::rc::Rc;

use crate::flash::base_local_data::BaseLocalData;
use crate::graph::graph::GraphContext;
use crate::graph::graph_part::GraphPartRef;
use crate::graph::graph_part::contains_part;
use crate::graph::graph_part::reachability::{LeadsToArgs, leads_to};
use crate::graph::graph_source::GraphSource;
use crate::graph::loop_::{Loop, LoopRef};
use crate::graph::throw_state::ThrowState;

use super::get_loops::opt_ptr_eq;
use super::hooks::can_be_break_candidate;

/// Last phase-1 loop + candidate flag of
/// [`get_loops_walk`].
pub(super) fn get_loops_last_p1(
    loops: &[LoopRef],
    part: &GraphPartRef,
    throw_states: &[ThrowState],
) -> (Option<LoopRef>, bool) {
    let mut last_p1: Option<LoopRef> = None;
    for el in loops {
        let borrowed = el.borrow();
        if borrowed.phase == 1 && borrowed.loop_break.is_none() {
            last_p1 = if opt_ptr_eq(borrowed.loop_continue.as_ref(), part) {
                None
            } else {
                Some(el.clone())
            };
        }
    }

    let mut can_be_candidate = true;
    if let Some(last_loop) = &last_p1 {
        let last_continue = last_loop.borrow().loop_continue.clone();
        for ts in throw_states {
            let cont_in_catch = last_continue
                .as_ref()
                .is_some_and(|c| contains_part(&ts.catch_parts, c));
            if !cont_in_catch && contains_part(&ts.catch_parts, part) {
                can_be_candidate = false;
                break;
            }
        }
    }
    (last_p1, can_be_candidate)
}

/// Arguments for [`get_loops_try_block`].
pub(super) struct GetLoopsTryArgs<'a1, 'a2, 'a3, 'a4, 'a5, 'a6, 'a7, 'a8> {
    pub(super) graph: &'a1 mut GraphContext,
    pub(super) code: &'a2 Rc<dyn GraphSource>,
    pub(super) local_data: &'a3 dyn BaseLocalData,
    pub(super) part: &'a4 GraphPartRef,
    pub(super) loops: &'a5 mut Vec<LoopRef>,
    pub(super) throw_states: &'a6 mut [ThrowState],
    pub(super) stop_part: Option<&'a7 [GraphPartRef]>,
    pub(super) last_p1: &'a8 Option<LoopRef>,
    pub(super) can_be_candidate: bool,
    pub(super) level: i32,
}

/// Outcome of [`get_loops_try_block`].
pub(super) struct GetLoopsTryOutcome {
    pub(super) is_loop: bool,
    pub(super) current_loop: Option<LoopRef>,
    pub(super) early_return: bool,
}

/// Break-candidate probe of [`get_loops_try_block`];
/// `true` sets early return.
pub(super) fn get_loops_try_candidate(
    args: GetLoopsTryArgs<'_, '_, '_, '_, '_, '_, '_, '_>,
    last_loop: &LoopRef,
) -> bool {
    let GetLoopsTryArgs {
        graph,
        code,
        local_data,
        part,
        loops,
        throw_states,
        level,
        ..
    } = args;
    if contains_part(&last_loop.borrow().break_candidates, part) {
        let mut borrowed = last_loop.borrow_mut();
        borrowed.break_candidates.push(part.clone());
        borrowed.break_candidates_levels.push(level);
        return true;
    }
    let loops2: Vec<LoopRef> = loops
        .iter()
        .filter(|el| !Rc::ptr_eq(el, last_loop))
        .cloned()
        .collect();
    for ts in throw_states.iter_mut() {
        if contains_part(&ts.throwing_parts, part) {
            ts.state *= -1;
        }
    }
    let last_continue = last_loop.borrow().loop_continue.clone();
    let leads = last_continue.as_ref().is_some_and(|target| {
        leads_to(LeadsToArgs {
            local_data,
            gr: graph,
            code: code.as_ref(),
            from: part,
            part: target,
            loops: &loops2,
            throw_states: &*throw_states,
            first_can_be_loop_continue: false,
        })
    });
    for ts in throw_states.iter_mut() {
        if contains_part(&ts.throwing_parts, part) {
            ts.state *= -1;
        }
    }
    if !leads && last_loop.borrow().break_candidates_locked == 0 {
        let mut borrowed = last_loop.borrow_mut();
        borrowed.break_candidates.push(part.clone());
        borrowed.break_candidates_levels.push(level);
        return true;
    }
    false
}

/// Try block of [`get_loops_walk`].
pub(super) fn get_loops_try_block(
    args: GetLoopsTryArgs<'_, '_, '_, '_, '_, '_, '_, '_>,
) -> GetLoopsTryOutcome {
    let GetLoopsTryArgs {
        graph,
        code,
        local_data,
        part,
        loops,
        throw_states,
        stop_part,
        last_p1,
        can_be_candidate,
        level,
    } = args;
    let mut is_loop = false;
    let mut current_loop: Option<LoopRef> = None;
    let mut early_return = false;
    // Java try block (finally restores ts.state = 1).
    if let Some(last_loop) = last_p1.clone()
        && can_be_candidate
        && can_be_break_candidate(graph, local_data, part, throw_states)
    {
        early_return = get_loops_try_candidate(
            GetLoopsTryArgs {
                graph: &mut *graph,
                code,
                local_data,
                part,
                loops: &mut *loops,
                throw_states: &mut *throw_states,
                stop_part,
                last_p1,
                can_be_candidate,
                level,
            },
            &last_loop,
        );
    }

    if !early_return {
        for el in loops.iter() {
            if opt_ptr_eq(el.borrow().loop_continue.as_ref(), part) {
                early_return = true;
                break;
            }
        }
    }
    if !early_return {
        if stop_part.is_some_and(|sp| contains_part(sp, part)) {
            early_return = true;
        } else {
            part.borrow_mut().level = level;
            is_loop = leads_to(LeadsToArgs {
                local_data,
                gr: graph,
                code: code.as_ref(),
                from: part,
                part: &part.clone(),
                loops: loops.as_slice(),
                throw_states: &*throw_states,
                first_can_be_loop_continue: false,
            });
            if is_loop {
                let created = Loop::new(
                    i64::try_from(loops.len()).unwrap_or(i64::MAX),
                    Some(part.clone()),
                    None,
                );
                {
                    let mut borrowed = created.borrow_mut();
                    borrowed.stop_parts = stop_part.map_or_else(Vec::new, <[GraphPartRef]>::to_vec);
                    borrowed.phase = 1;
                }
                loops.push(created.clone());
                current_loop = Some(created);
            }
        }
    }
    GetLoopsTryOutcome {
        is_loop,
        current_loop,
        early_return,
    }
}
