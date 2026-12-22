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

use crate::graph::graph::finalize::FinalizeLoopArgs;
use crate::graph::graph_part::reachability::LeadsToArgs;
use std::rc::Rc;

use super::common_part::get_most_common_part;
use super::finalize::finalize_loop;
use super::hooks::can_be_break_candidate;
use super::hooks::check_get_loops_part;
use super::hooks::part_is_switch;
use super::hooks_dispatch::check_part;
use super::reachability::get_common_part;
use crate::graph::graph_part::GraphPartRef;
use crate::graph::graph_part::contains_part;
use crate::graph::graph_part::reachability::leads_to;
use crate::graph::loop_::{Loop, LoopRef};

fn opt_ptr_eq(a: Option<&GraphPartRef>, b: &GraphPartRef) -> bool {
    a.is_some_and(|part| Rc::ptr_eq(part, b))
}

use super::get_loops_args::{GetLoopsWalkArgs, WalkBranchesArgs};

#[expect(
    clippy::cognitive_complexity,
    clippy::too_many_lines,
    reason = "threaded values cross call layers unchanged; no bundle covers this working set"
)]
pub(crate) fn get_loops_walk(args: GetLoopsWalkArgs<'_, '_, '_, '_, '_, '_, '_, '_>) {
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

        let mut last_p1: Option<LoopRef> = None;
        for el in loops.iter() {
            let borrowed = el.borrow();
            if borrowed.phase == 1 && borrowed.loop_break.is_none() {
                last_p1 = if opt_ptr_eq(borrowed.loop_continue.as_ref(), &part) {
                    None
                } else {
                    Some(el.clone())
                };
            }
        }

        let mut can_be_candidate = true;
        if let Some(last_loop) = &last_p1 {
            let last_continue = last_loop.borrow().loop_continue.clone();
            for ts in throw_states.iter() {
                let cont_in_catch = last_continue
                    .as_ref()
                    .is_some_and(|c| contains_part(&ts.catch_parts, c));
                if !cont_in_catch && contains_part(&ts.catch_parts, &part) {
                    can_be_candidate = false;
                    break;
                }
            }
        }

        let mut is_loop = false;
        let mut current_loop: Option<LoopRef> = None;
        let mut early_return = false;
        {
            // Java try block (finally restores ts.state = 1).
            if let Some(last_loop) = last_p1.clone()
                && can_be_candidate
                && can_be_break_candidate(graph, local_data, &part, throw_states)
            {
                if contains_part(&last_loop.borrow().break_candidates, &part) {
                    let mut borrowed = last_loop.borrow_mut();
                    borrowed.break_candidates.push(part.clone());
                    borrowed.break_candidates_levels.push(level);
                    early_return = true;
                } else {
                    let loops2: Vec<LoopRef> = loops
                        .iter()
                        .filter(|el| !Rc::ptr_eq(el, &last_loop))
                        .cloned()
                        .collect();
                    for ts in throw_states.iter_mut() {
                        if contains_part(&ts.throwing_parts, &part) {
                            ts.state *= -1;
                        }
                    }
                    let last_continue = last_loop.borrow().loop_continue.clone();
                    let leads = last_continue.as_ref().is_some_and(|target| {
                        leads_to(LeadsToArgs {
                            local_data,
                            gr: graph,
                            code: code.as_ref(),
                            from: &part,
                            part: target,
                            loops: &loops2,
                            throw_states: &*throw_states,
                            first_can_be_loop_continue: false,
                        })
                    });
                    for ts in throw_states.iter_mut() {
                        if contains_part(&ts.throwing_parts, &part) {
                            ts.state *= -1;
                        }
                    }
                    if !leads && last_loop.borrow().break_candidates_locked == 0 {
                        let mut borrowed = last_loop.borrow_mut();
                        borrowed.break_candidates.push(part.clone());
                        borrowed.break_candidates_levels.push(level);
                        early_return = true;
                    }
                }
            }

            if !early_return {
                for el in loops.iter() {
                    if opt_ptr_eq(el.borrow().loop_continue.as_ref(), &part) {
                        early_return = true;
                        break;
                    }
                }
            }
            if !early_return {
                if stop_part.is_some_and(|sp| contains_part(sp, &part)) {
                    early_return = true;
                } else {
                    part.borrow_mut().level = level;
                    is_loop = leads_to(LeadsToArgs {
                        local_data,
                        gr: graph,
                        code: code.as_ref(),
                        from: &part,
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
                            borrowed.stop_parts =
                                stop_part.map_or_else(Vec::new, <[GraphPartRef]>::to_vec);
                            borrowed.phase = 1;
                        }
                        loops.push(created.clone());
                        current_loop = Some(created);
                    }
                }
            }
        }
        for ts in throw_states.iter_mut() {
            if contains_part(&ts.throwing_parts, &part) {
                ts.state = 1;
            }
        }
        if early_return {
            return;
        }

        let throw_targets: Vec<GraphPartRef> = throw_states
            .iter()
            .filter(|ts| contains_part(&ts.throwing_parts, &part))
            .filter_map(|ts| ts.target_part.clone())
            .collect();
        for target in throw_targets {
            if !contains_part(visited, &target) {
                get_loops_walk(GetLoopsWalkArgs {
                    graph,
                    code,
                    local_data,
                    part_in: &target,
                    loops,
                    throw_states,
                    stop_part,
                    first: false,
                    visited,
                    level,
                });
            }
        }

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
            finalize_loop(FinalizeLoopArgs {
                graph,
                code,
                local_data,
                current_loop: &current,
                loops,
                throw_states,
                stop_part,
                visited,
                level,
            });
        }
        break;
    }
}

#[expect(
    clippy::too_many_lines,
    reason = "sequential phases over shared mutable state; splitting would thread the same locals through helpers"
)]
fn walk_branches(args: WalkBranchesArgs<'_, '_, '_, '_, '_, '_, '_, '_>) -> Option<GraphPartRef> {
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
        is_loop,
        has_current_loop,
    } = args;
    let next_parts = part.borrow().next_parts.clone();
    if next_parts.len() == 2 && !part_is_switch(graph, part) {
        let next = get_common_part(
            graph,
            local_data,
            Some(part),
            &next_parts,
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
    } else if next_parts.len() > 2 || part_is_switch(graph, part) {
        let next = get_most_common_part(
            graph,
            local_data,
            &next_parts,
            loops.as_slice(),
            &*throw_states,
            stop_part.unwrap_or(&[]),
        );
        for p in &next_parts {
            let mut stop2 = stop_part.map_or_else(Vec::new, <[GraphPartRef]>::to_vec);
            if let Some(n) = &next {
                stop2.push(n.clone());
            }
            for p2 in &next_parts {
                if !Rc::ptr_eq(p2, p) && !contains_part(&stop2, p2) {
                    stop2.push(p2.clone());
                }
            }
            if next.as_ref().is_none_or(|n| !Rc::ptr_eq(n, p)) {
                get_loops_walk(GetLoopsWalkArgs {
                    graph,
                    code,
                    local_data,
                    part_in: p,
                    loops,
                    throw_states,
                    stop_part: Some(&stop2),
                    first: false,
                    visited,
                    level: level + 1,
                });
            }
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
    } else if next_parts.len() == 1 {
        if !is_loop || !has_current_loop {
            // Java also sets its (never-read) `first` flag.
            return Some(next_parts[0].clone());
        }
        get_loops_walk(GetLoopsWalkArgs {
            graph,
            code,
            local_data,
            part_in: &next_parts[0],
            loops,
            throw_states,
            stop_part,
            first: false,
            visited,
            level,
        });
    }
    None
}
